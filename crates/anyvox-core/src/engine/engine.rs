//! Engine: owns both directions and applies commands.
//!
//! Synchronous and thread-free: the worker (or a test, in virtual time)
//! calls [`Engine::handle`] for each command and [`Engine::tick`] every
//! 10 ms, then reads [`Engine::snapshot`] and [`Engine::next_event`].
//! Commands are applied in `commands.rs` (API keys in `keys.rs`), the
//! snapshot and periodic events are published in `publish.rs`.
//! Both directions run on [`OutboundDirection`]: outbound (microphone to
//! cable) and inbound (call application to headphones, `inbound.rs`); they
//! share the renewal slot, so never more than three sessions are open, and
//! each screens what it hears against what the other played (echo).
//! In the "listen" mode only the inbound direction runs, on the listened
//! application, which is lowered while its translation plays (`listen.rs`).

use std::fmt;
use std::sync::Arc;

use crate::api::event::EngineEvent;
use crate::api::reply::Reply;
use crate::api::snapshot::EngineSnapshot;
use crate::config::direction::Direction;
use crate::config::listen_volume::listen_depth;
use crate::config::mode::Mode;
use crate::config::settings::Settings;
use crate::engine::device_watch::{
    DeviceWatch, resolve_cable, resolve_headphones, resolve_microphone, scan, scan_apps,
};
use crate::engine::direction::{Events, OutboundDirection};
use crate::engine::key_startup;
use crate::engine::source_target::SourceTarget;
use crate::engine::toggle::TranslationToggle;
use crate::error::ErrorCode;
use crate::listen::app_lowering::AppLowering;
use crate::listen::ducker::DuckerConfig;
use crate::ports::active_key::ActiveKeyCell;
use crate::ports::app_audio::AppAudioCatalog;
use crate::ports::app_volume::AppVolume;
use crate::ports::clock::{Clock, Timestamp};
use crate::ports::devices::DeviceCatalog;
use crate::ports::key_vault::KeyVault;
use crate::ports::notify::Notify;
use crate::ports::settings_store::SettingsStore;
use crate::ports::translation::{SessionConfig, TranslationConnector};
use crate::ports::virtual_mic::VirtualMic;
use crate::ports::volume_restore::VolumeRestoreStore;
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
    /// Applications producing audio and their capture (inbound source).
    pub apps: Arc<dyn AppAudioCatalog>,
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
    /// Volume of the listened application ("listen" mode).
    pub app_volume: Arc<dyn AppVolume>,
    /// Journal of the listened application's own volume, so it is set
    /// back even after a crash.
    pub volume_restore: Arc<dyn VolumeRestoreStore>,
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
    pub(super) inbound: OutboundDirection,
    pub(super) watch: DeviceWatch,
    /// Lowering of the listened application ("listen" mode).
    pub(super) lowering: AppLowering,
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
        let watch = DeviceWatch::with_apps(deps.devices.as_ref(), deps.apps.as_ref());
        let snapshot = EngineSnapshot {
            settings,
            api_key_present: api_keys.active_present(),
            api_keys,
            ..EngineSnapshot::default()
        };
        let mut outbound = OutboundDirection::new(&policy);
        outbound.set_speaker_mode(snapshot.settings.speaker_mode);
        let lowering = AppLowering::new(
            DuckerConfig::default(),
            listen_depth(snapshot.settings.listen_volume),
        );
        let mut engine = Self {
            outbound,
            lowering,
            inbound: OutboundDirection::inbound(&policy, snapshot.settings.translation_volume),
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
        engine.recover_app_volume();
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
        self.inbound.check_streams(&mut self.events);
        let retry = (self.snapshot.mode != Mode::Listen && !self.outbound.streams_complete())
            || (self.inbound_source().is_some() && !self.inbound.streams_complete())
            || self.volumes_pending();
        if self.watch.due(now, retry) {
            self.refresh_devices();
        }
        self.outbound
            .run(now, self.inbound.played(), &mut self.events);
        self.share_quota(Direction::Outbound);
        self.inbound
            .run(now, self.outbound.played(), &mut self.events);
        self.share_quota(Direction::Inbound);
        self.update_listen_lowering(now);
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

    /// The direction `direction`.
    pub(super) fn direction_mut(&mut self, direction: Direction) -> &mut OutboundDirection {
        match direction {
            Direction::Outbound => &mut self.outbound,
            Direction::Inbound => &mut self.inbound,
        }
    }

    /// Creates or reconfigures both directions' sessions from the settings.
    /// Without languages there is no session: the outbound direction passes
    /// the original voice through, the inbound one plays nothing.
    pub(super) fn configure_session(&mut self) {
        for direction in [Direction::Outbound, Direction::Inbound] {
            self.configure_session_keeping(direction, None, None);
        }
    }

    /// As [`Engine::configure_session`] for `direction`; a new supervisor
    /// starts blocked by `carried` (the replaced one's block), before it is
    /// switched on or told of speech in progress, so it never connects past
    /// that block, and takes over the sessions of `previous` while they
    /// close, so its own sessions wait for room. Outbound translates into the other
    /// party's language, inbound into the user's.
    fn configure_session_keeping(
        &mut self,
        direction: Direction,
        carried: Option<BlockCause>,
        previous: Option<Supervisor>,
    ) {
        let Some(pair) = self.snapshot.settings.languages.as_ref() else {
            return;
        };
        let target_language = match direction {
            Direction::Outbound => pair.theirs.clone(),
            Direction::Inbound => pair.mine.clone(),
        };
        let config = SessionConfig {
            target_language,
            voice: self.snapshot.settings.voice.clone(),
        };
        if let Some(supervisor) = self.direction_mut(direction).supervisor_mut() {
            supervisor.set_config(config);
            return;
        }
        let mut supervisor = Supervisor::new(
            Arc::clone(&self.deps.connector),
            Arc::clone(&self.deps.clock),
            self.gate.clone(),
            config,
            self.policy,
            // The engine polls every 10 ms; no wake-up needed.
            Notify::noop(),
        );
        if let Some(previous) = previous {
            supervisor.take_over_closing(previous);
        }
        let now = self.deps.clock.now();
        let mut events = std::mem::take(&mut self.events);
        self.direction_mut(direction)
            .install_supervisor(supervisor, carried, now, &mut events);
        self.events = events;
    }

    /// Replaces both supervisors by fresh ones, closing their sessions; a
    /// block (missing key, quota...) is kept.
    pub(super) fn renew_supervisor(&mut self) {
        self.renew_supervisor_keeping(|_| true);
    }

    /// Replaces both supervisors by fresh ones, closing their sessions; a
    /// block is kept when `keep` says so, restored before the new
    /// supervisor may connect. The closing sessions still count: the new
    /// supervisors wait for them before opening their own, so never more
    /// than three sessions are open, even during the swap.
    pub(super) fn renew_supervisor_keeping(&mut self, keep: impl Fn(BlockCause) -> bool) {
        for direction in [Direction::Outbound, Direction::Inbound] {
            let previous = self.direction_mut(direction).take_supervisor();
            let cause = previous
                .as_ref()
                .and_then(Supervisor::block_cause)
                .filter(|cause| keep(*cause));
            self.configure_session_keeping(direction, cause, previous);
        }
    }

    /// Switches each direction on or off following the mode. Outbound: in
    /// the call mode, the global switch and the direction's own setting;
    /// the "try my voice" mode translates as long as it lasts. Inbound: in
    /// the call mode, with the global switch, its own setting and a call
    /// application chosen; in the "listen" mode, with the global switch and
    /// an application chosen. The listened application is set back to its
    /// own level as soon as listening stops.
    pub(super) fn apply_activity(&mut self) {
        let settings = &self.snapshot.settings;
        let on = self.toggle.is_on();
        let (outbound, inbound) = match self.snapshot.mode {
            Mode::Call => (
                on && settings.outbound_enabled,
                on && settings.inbound_enabled && settings.call_app.is_some(),
            ),
            Mode::TryVoice => (true, false),
            Mode::Listen => (false, on && settings.listen_app.is_some()),
        };
        let now = self.deps.clock.now();
        self.outbound.set_active(outbound, now, &mut self.events);
        self.inbound.set_active(inbound, now, &mut self.events);
        if !self.is_listening() {
            self.restore_listen_volume();
        }
    }

    /// Where the inbound direction listens: the chosen call application in
    /// the call mode, the listened application in the "listen" mode.
    pub(super) fn inbound_source(&self) -> Option<SourceTarget> {
        match self.snapshot.mode {
            Mode::Call => self
                .snapshot
                .settings
                .call_app
                .clone()
                .map(SourceTarget::App),
            Mode::TryVoice => None,
            Mode::Listen => self
                .snapshot
                .settings
                .listen_app
                .clone()
                .map(SourceTarget::App),
        }
    }

    /// Re-reads devices and reopens streams on the chosen endpoints: the
    /// output is the cable in the call mode, the headphones in the "try my
    /// voice" mode; the outbound streams stay closed in the "listen" mode.
    /// A listened application's level left lowered (crash, application
    /// gone) is set back once it plays again.
    pub(super) fn refresh_devices(&mut self) {
        let mut devices = self.snapshot.devices.clone();
        let error = scan(
            self.deps.devices.as_ref(),
            self.deps.virtual_mic.as_ref(),
            &mut devices,
        )
        .or(scan_apps(self.deps.apps.as_ref(), &mut devices));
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
        )
        .map(SourceTarget::Device);
        let headphones = resolve_headphones(
            &self.snapshot.devices.render,
            self.snapshot.settings.headphones.as_ref(),
            resolve_cable(&self.snapshot.devices.virtual_mic).as_ref(),
        );
        let cable = resolve_cable(&self.snapshot.devices.virtual_mic);
        let output = match self.snapshot.mode {
            Mode::Call => Some((cable, ErrorCode::VirtualMicMissing)),
            Mode::TryVoice => Some((headphones.clone(), ErrorCode::DeviceNotFound)),
            Mode::Listen => None,
        };
        match output {
            Some((output, missing)) => self.outbound.sync_streams_to(
                self.deps.devices.as_ref(),
                None,
                microphone.as_ref(),
                output.as_ref(),
                missing,
                &mut self.events,
            ),
            None => self.outbound.close_streams(),
        }
        self.sync_inbound_streams(headphones.as_ref());
        self.restore_pending_volumes();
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
