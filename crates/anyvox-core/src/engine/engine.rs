//! Engine: owns both directions and applies commands.
//!
//! Synchronous and thread-free: the worker (or a test, in virtual time)
//! calls [`Engine::handle`] for each command and [`Engine::tick`] every
//! 10 ms, then reads [`Engine::snapshot`] and [`Engine::next_event`].
//! Commands are applied in `commands.rs` (API keys in `keys.rs`), the
//! snapshot and periodic events are published in `publish.rs`.
//! Only the outbound direction exists for now; the inbound snapshot stays
//! [`SessionState::Off`](crate::session::state::SessionState::Off).

use std::fmt;
use std::sync::Arc;

use crate::api::event::EngineEvent;
use crate::api::reply::Reply;
use crate::api::snapshot::EngineSnapshot;
use crate::config::mode::Mode;
use crate::config::settings::Settings;
use crate::engine::device_watch::{
    DeviceWatch, resolve_cable, resolve_headphones, resolve_microphone, scan,
};
use crate::engine::direction::{Events, OutboundDirection};
use crate::engine::key_startup;
use crate::engine::toggle::TranslationToggle;
use crate::error::ErrorCode;
use crate::ports::active_key::ActiveKeyCell;
use crate::ports::clock::{Clock, Timestamp};
use crate::ports::devices::DeviceCatalog;
use crate::ports::key_vault::KeyVault;
use crate::ports::notify::Notify;
use crate::ports::settings_store::SettingsStore;
use crate::ports::translation::{SessionConfig, TranslationConnector};
use crate::ports::virtual_mic::VirtualMic;
use crate::session::gate::RenewalGate;
use crate::session::policy::Policy;
use crate::session::state::BlockCause;
use crate::session::supervisor::Supervisor;

/// A command's reply and its answer, sent once the snapshot is published.
pub(super) type PendingReply = (Reply<Result<(), ErrorCode>>, Result<(), ErrorCode>);

/// Adapters the engine runs on.
#[derive(Clone)]
pub struct EngineDeps {
    /// Time source.
    pub clock: Arc<dyn Clock>,
    /// Translation service.
    pub connector: Arc<dyn TranslationConnector>,
    /// Audio endpoints.
    pub devices: Arc<dyn DeviceCatalog>,
    /// Virtual microphone detection.
    pub virtual_mic: Arc<dyn VirtualMic>,
    /// API key storage, one key per slot.
    pub keys: Arc<dyn KeyVault>,
    /// Slot in use, shared with the connector's
    /// [`ActiveKeyStore`](crate::ports::active_key::ActiveKeyStore); the
    /// engine sets it.
    pub active_key: ActiveKeyCell,
    /// Settings storage.
    pub settings: Arc<dyn SettingsStore>,
}

impl fmt::Debug for EngineDeps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineDeps").finish_non_exhaustive()
    }
}

/// The whole engine, driven by commands and ticks.
#[derive(Debug)]
pub struct Engine {
    pub(super) deps: EngineDeps,
    pub(super) policy: Policy,
    pub(super) gate: RenewalGate,
    pub(super) toggle: TranslationToggle,
    pub(super) outbound: OutboundDirection,
    pub(super) watch: DeviceWatch,
    pub(super) snapshot: EngineSnapshot,
    pub(super) events: Events,
    pub(super) levels_subscribed: bool,
    pub(super) shut_down: bool,
    pub(super) changed: bool,
    pub(super) last_levels: Option<Timestamp>,
    pub(super) last_usage: Option<Timestamp>,
    pub(super) usage_pending: bool,
    pub(super) last_counters: Option<Timestamp>,
    pub(super) counters_pending: bool,
    scan_error: Option<ErrorCode>,
    /// Answers held until the snapshot showing their effect is published.
    pub(super) replies: Vec<PendingReply>,
}

impl Engine {
    /// Loads settings and key presence, scans devices and opens streams.
    /// Translation starts off. The saved key slot is used unless it is
    /// empty while the other holds a key.
    pub fn new(deps: EngineDeps, policy: Policy) -> Self {
        let mut events = Events::new();
        let (settings, settings_read) = match deps.settings.load() {
            Ok(saved) => (saved.unwrap_or_default(), true),
            Err(code) => {
                events.push_back(EngineEvent::Error {
                    direction: None,
                    code,
                });
                (Settings::default(), false)
            }
        };
        let startup =
            key_startup::load_presence(deps.keys.as_ref(), settings.active_key, &mut events);
        let api_keys = startup.snapshot();
        deps.active_key.set(api_keys.active);
        let watch = DeviceWatch::new(deps.devices.as_ref());
        let snapshot = EngineSnapshot {
            settings,
            api_key_present: api_keys.active_present(),
            api_keys,
            ..EngineSnapshot::default()
        };
        let mut engine = Self {
            outbound: OutboundDirection::new(&policy),
            deps,
            policy,
            gate: RenewalGate::new(),
            toggle: TranslationToggle::new(),
            watch,
            snapshot,
            events,
            levels_subscribed: false,
            shut_down: false,
            changed: true,
            last_levels: None,
            last_usage: None,
            usage_pending: false,
            last_counters: None,
            counters_pending: false,
            scan_error: None,
            replies: Vec::new(),
        };
        engine.settle_startup_key(&startup, settings_read);
        engine.configure_session();
        let now = engine.deps.clock.now();
        if engine.watch.due(now, true) {
            engine.refresh_devices();
        }
        engine.publish(now);
        engine
    }

    /// Runs the blocks due now and refreshes devices when needed.
    pub fn tick(&mut self) {
        if self.shut_down {
            return;
        }
        let now = self.deps.clock.now();
        self.outbound.check_streams(&mut self.events);
        let retry = !self.outbound.streams_complete();
        if self.watch.due(now, retry) {
            self.refresh_devices();
        }
        self.outbound.run(now, &mut self.events);
        self.publish(now);
    }

    /// Current state, for any window.
    pub fn snapshot(&self) -> &EngineSnapshot {
        &self.snapshot
    }

    /// Whether the snapshot changed since the last call.
    pub fn take_snapshot_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Next event to hand out, oldest first.
    pub fn next_event(&mut self) -> Option<EngineEvent> {
        self.events.pop_front()
    }

    /// Sends the answers held back by the last commands. Called once the
    /// snapshot is published, so a caller woken by an answer reads a
    /// snapshot that already shows its effect.
    pub fn send_replies(&mut self) {
        for (reply, answer) in self.replies.drain(..) {
            reply.send(answer);
        }
    }

    /// Whether [`EngineCommand::Shutdown`](crate::api::command::EngineCommand::Shutdown)
    /// was handled.
    pub fn is_shut_down(&self) -> bool {
        self.shut_down
    }

    /// Creates or reconfigures the outbound session from the settings.
    /// Without languages there is no session: the direction passes the
    /// original voice through.
    pub(super) fn configure_session(&mut self) {
        self.configure_session_keeping(None);
    }

    /// As [`Engine::configure_session`]; a new supervisor starts blocked by
    /// `carried` (the replaced one's block), before it is switched on or
    /// told of speech in progress, so it never connects past that block.
    fn configure_session_keeping(&mut self, carried: Option<BlockCause>) {
        let Some(pair) = self.snapshot.settings.languages.as_ref() else {
            return;
        };
        let config = SessionConfig {
            target_language: pair.theirs.clone(),
            voice: self.snapshot.settings.voice.clone(),
        };
        if let Some(supervisor) = self.outbound.supervisor_mut() {
            supervisor.set_config(config);
            return;
        }
        let supervisor = Supervisor::new(
            Arc::clone(&self.deps.connector),
            Arc::clone(&self.deps.clock),
            self.gate.clone(),
            config,
            self.policy,
            // The engine polls every 10 ms; no wake-up needed.
            Notify::noop(),
        );
        let now = self.deps.clock.now();
        self.outbound
            .install_supervisor(supervisor, carried, now, &mut self.events);
    }

    /// Replaces the outbound supervisor by a fresh one, closing its
    /// sessions; a block (missing key, quota...) is kept.
    pub(super) fn renew_supervisor(&mut self) {
        self.renew_supervisor_keeping(|_| true);
    }

    /// Replaces the outbound supervisor by a fresh one, closing its
    /// sessions; its block is kept when `keep` says so, restored before the
    /// new supervisor may connect.
    pub(super) fn renew_supervisor_keeping(&mut self, keep: impl FnOnce(BlockCause) -> bool) {
        let cause = self.outbound.drop_supervisor().filter(|cause| keep(*cause));
        self.configure_session_keeping(cause);
    }

    /// Switches the outbound direction on or off following the mode: in the
    /// call mode, the global switch and the direction's own setting; the
    /// "try my voice" mode translates as long as it lasts.
    pub(super) fn apply_activity(&mut self) {
        let active = match self.snapshot.mode {
            Mode::Call => self.toggle.is_on() && self.snapshot.settings.outbound_enabled,
            Mode::TryVoice => true,
        };
        let now = self.deps.clock.now();
        self.outbound.set_active(active, now, &mut self.events);
    }

    /// Re-reads devices and reopens streams on the chosen endpoints: the
    /// output is the cable in the call mode, the headphones in the "try my
    /// voice" mode.
    pub(super) fn refresh_devices(&mut self) {
        let mut devices = self.snapshot.devices.clone();
        let error = scan(
            self.deps.devices.as_ref(),
            self.deps.virtual_mic.as_ref(),
            &mut devices,
        );
        if error != self.scan_error {
            self.scan_error = error;
            if let Some(code) = error {
                self.events.push_back(EngineEvent::Error {
                    direction: None,
                    code,
                });
            }
        }
        if devices != self.snapshot.devices {
            self.snapshot.devices = devices;
            self.changed = true;
            self.events.push_back(EngineEvent::DevicesChanged);
        }
        let microphone = resolve_microphone(
            &self.snapshot.devices.capture,
            self.snapshot.settings.microphone.as_ref(),
        );
        let cable = resolve_cable(&self.snapshot.devices.virtual_mic);
        let (output, missing) = match self.snapshot.mode {
            Mode::Call => (cable, ErrorCode::VirtualMicMissing),
            Mode::TryVoice => (
                resolve_headphones(
                    &self.snapshot.devices.render,
                    self.snapshot.settings.headphones.as_ref(),
                    cable.as_ref(),
                ),
                ErrorCode::DeviceNotFound,
            ),
        };
        self.outbound.sync_streams_to(
            self.deps.devices.as_ref(),
            microphone.as_ref(),
            output.as_ref(),
            missing,
            &mut self.events,
        );
    }

    /// Updates the settings with `edit`, saves them and announces the
    /// change; returns whether anything changed.
    pub(super) fn edit_settings(&mut self, edit: impl FnOnce(&mut Settings)) -> bool {
        let mut settings = self.snapshot.settings.clone();
        edit(&mut settings);
        if settings == self.snapshot.settings {
            return false;
        }
        if let Err(code) = self.deps.settings.save(&settings) {
            self.events.push_back(EngineEvent::Error {
                direction: None,
                code,
            });
        }
        self.snapshot.settings = settings.clone();
        self.changed = true;
        self.events
            .push_back(EngineEvent::SettingsChanged(settings));
        true
    }

    /// Marks the snapshot as changed.
    pub(super) fn mark_changed(&mut self) {
        self.changed = true;
    }
}
