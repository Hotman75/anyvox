//! Engine: owns both directions and applies commands.
//!
//! Synchronous and thread-free: the worker (or a test, in virtual time)
//! calls [`Engine::handle`] for each command and [`Engine::tick`] every
//! 10 ms, then reads [`Engine::snapshot`] and [`Engine::next_event`].
//! Commands are applied in `commands.rs` (API keys in `keys.rs`), the
//! snapshot and periodic events are published in `publish.rs`.
//! Both directions run on [`OutboundDirection`]: outbound (microphone to
//! cable) and inbound (call application to headphones, `inbound.rs`); they
//! share the renewal slot, so never more than three sessions are open (four
//! while two voices are told apart, `separation.rs`), and
//! each screens what it hears against what the other played (echo).
//! Which direction runs, and how, follows the mode's assembly
//! (`assembly.rs`, applied in `apply_assembly.rs`); in the "listen" mode
//! the listened application is lowered while its translation plays
//! (`voice_over.rs`).

use std::fmt;
use std::sync::Arc;

use crate::api::assembly::Assembly;
use crate::api::event::EngineEvent;
use crate::api::reply::Reply;
use crate::api::snapshot::DevicesInUse;
use crate::api::snapshot::EngineSnapshot;
use crate::audio::playback_stats::PlaybackStats;
use crate::config::direction::Direction;
use crate::config::original_volume::original_depth;
use crate::config::pricing::PriceList;
use crate::config::settings::Settings;
use crate::config::voices::VoiceChoice;
use crate::engine::device_watch::{
    DeviceWatch, resolve_cable, resolve_headphones, resolve_microphone, scan, scan_apps,
    used_device,
};
use crate::engine::direction::{Events, OutboundDirection};
use crate::engine::key_startup;
use crate::engine::people::{PeopleControl, people_voices};
use crate::engine::separation::SeparationControl;
use crate::engine::source_target::SourceTarget;
use crate::engine::toggle::TranslationToggle;
use crate::engine::usage_accounts::UsageAccounts;
use crate::error::ErrorCode;
use crate::listen::app_lowering::AppLowering;
use crate::listen::ducker::DuckerConfig;
use crate::people::MAX_PEOPLE;
use crate::pipeline::recording::RecordedAudio;
use crate::ports::active_key::ActiveKeyCell;
use crate::ports::app_audio::AppAudioCatalog;
use crate::ports::app_volume::AppVolume;
use crate::ports::calendar::Calendar;
use crate::ports::clock::{Clock, Timestamp};
use crate::ports::devices::{DeviceCatalog, DeviceId};
use crate::ports::key_vault::KeyVault;
use crate::ports::notify::Notify;
use crate::ports::separator::VoiceSeparation;
use crate::ports::settings_store::SettingsStore;
use crate::ports::translation::{SessionConfig, TranslationConnector};
use crate::ports::usage_store::UsageStore;
use crate::ports::virtual_mic::VirtualMic;
use crate::ports::voice_print::VoicePrints;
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
    /// Storage of the day's and the month's usage. Saved on the engine's
    /// thread: a store writing to a disk defers it.
    pub usage: Arc<dyn UsageStore>,
    /// Local date, for the day's and the month's usage.
    pub calendar: Arc<dyn Calendar>,
    /// Prices and free tier of the service.
    pub pricing: PriceList,
    /// Tells two people speaking at once apart.
    pub separation: Arc<dyn VoiceSeparation>,
    /// Tells the people of a conversation apart by their voices.
    pub voice_prints: Arc<dyn VoicePrints>,
    /// Voice of each person until the user chooses another one: two for
    /// deep voices, then two for high ones.
    pub people_voices: [VoiceChoice; MAX_PEOPLE],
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
    /// Chains of the current mode, from the mode and the settings.
    pub(super) assembly: Assembly,
    pub(super) snapshot: EngineSnapshot,
    pub(super) events: Events,
    pub(super) levels_subscribed: bool,
    pub(super) shut_down: bool,
    pub(super) changed: bool,
    pub(super) last_levels: Option<Timestamp>,
    pub(super) last_envelope: Option<Timestamp>,
    pub(super) last_usage: Option<Timestamp>,
    pub(super) usage_pending: bool,
    pub(super) last_counters: Option<Timestamp>,
    pub(super) counters_pending: bool,
    scan_error: Option<ErrorCode>,
    /// Answers held until the snapshot showing their effect is published.
    pub(super) replies: Vec<PendingReply>,
    /// Stopped recording ("speak" to a file), kept until saved elsewhere or
    /// discarded: a new start is refused meanwhile.
    pub(super) recorded: Option<Arc<RecordedAudio>>,
    /// The application is writing the recording to a file.
    pub(super) recording_saving: bool,
    /// Since when nothing is heard while translation is on (automatic stop).
    pub(super) quiet_since: Option<Timestamp>,
    /// Playback counters (outbound, inbound) when translation was switched on.
    pub(super) playback_at_start: [PlaybackStats; 2],
    /// Usage of the session, the day and the month.
    pub(super) accounts: UsageAccounts,
    /// Whether the month's cap held translation back at the last check.
    pub(super) budget_spent: bool,
    /// Separation of two voices in the inbound direction.
    pub(super) separation: SeparationControl,
    /// A voice for each person in the inbound direction.
    pub(super) people: PeopleControl,
}

impl Engine {
    /// Loads settings and key presence, scans devices and opens streams.
    /// Translation starts off. The saved key slot is used unless it is
    /// empty while the other holds a key. The engine starts in the mode the
    /// settings choose.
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
        let (accounts, saved_usage) = UsageAccounts::load(&deps, &mut events);
        let snapshot = EngineSnapshot {
            mode: settings.start_mode.into(),
            usage: accounts.ledger.snapshot(),
            saved_usage,
            pricing: deps.pricing.clone(),
            people_voices: people_voices(&settings, &deps.people_voices),
            settings,
            api_key_present: api_keys.active_present(),
            api_keys,
            ..EngineSnapshot::default()
        };
        let outbound = OutboundDirection::new(&policy);
        let lowering = AppLowering::new(
            DuckerConfig::default(),
            original_depth(snapshot.settings.original_volume),
        );
        let mut engine = Self {
            outbound,
            lowering,
            assembly: Assembly::default(),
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
            last_envelope: None,
            last_usage: None,
            usage_pending: false,
            last_counters: None,
            counters_pending: false,
            scan_error: None,
            replies: Vec::new(),
            recorded: None,
            recording_saving: false,
            quiet_since: None,
            playback_at_start: [PlaybackStats::default(); 2],
            accounts,
            budget_spent: false,
            separation: SeparationControl::default(),
            people: PeopleControl::default(),
        };
        engine.reassemble();
        engine.enter_assembly();
        engine.settle_startup_key(&startup, settings_read);
        engine.recover_app_volume();
        engine.configure_session();
        let now = engine.deps.clock.now();
        if engine.watch.due(now, true) {
            engine.refresh_devices();
        }
        engine.update_voices(now);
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
        let retry = self.streams_missing() || self.volumes_pending();
        if self.watch.due(now, retry) {
            self.refresh_devices();
        }
        self.outbound
            .run(now, self.inbound.played(), &mut self.events);
        self.share_quota(Direction::Outbound);
        self.inbound
            .run(now, self.outbound.played(), &mut self.events);
        self.share_quota(Direction::Inbound);
        self.update_voices(now);
        self.update_listen_lowering(now);
        self.check_recording_full();
        self.check_idle_stop(now);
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
            self.configure_direction(direction);
        }
        self.configure_extras();
    }

    /// As [`Engine::configure_session`] for `direction` alone.
    pub(super) fn configure_direction(&mut self, direction: Direction) {
        self.configure_session_keeping(direction, None, None);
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
        let voice = if direction == Direction::Inbound && self.has_first_person() {
            &self.snapshot.people_voices[0]
        } else {
            self.snapshot.settings.voice(direction)
        };
        let config = SessionConfig {
            target_language,
            voice: voice.clone(),
        };
        let current = self.direction_mut(direction);
        if let Some(supervisor) = current.supervisor_mut() {
            supervisor.set_config(config);
            current.state_mut().reset_untranslated();
            return;
        }
        let supervisor = self.new_supervisor(config, previous);
        let now = self.deps.clock.now();
        let mut events = std::mem::take(&mut self.events);
        self.direction_mut(direction)
            .install_supervisor(supervisor, carried, now, &mut events);
        self.events = events;
    }

    /// A supervisor opening sessions with `config`, once those of `previous`
    /// leave room.
    pub(super) fn new_supervisor(
        &self,
        config: SessionConfig,
        previous: Option<Supervisor>,
    ) -> Supervisor {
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
        supervisor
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
    /// than three sessions are open (four while two voices are told apart,
    /// six while each person has a voice), even during the swap.
    pub(super) fn renew_supervisor_keeping(&mut self, keep: impl Fn(BlockCause) -> bool) {
        for direction in [Direction::Outbound, Direction::Inbound] {
            let previous = self.direction_mut(direction).take_supervisor();
            let cause = previous
                .as_ref()
                .and_then(Supervisor::block_cause)
                .filter(|cause| keep(*cause));
            self.configure_session_keeping(direction, cause, previous);
        }
        self.renew_extras(keep);
    }

    /// Re-reads devices and reopens streams on the endpoints the assembly
    /// chooses: the voice chain's microphone and output (the cable, or a
    /// playback device), closed without a voice chain; the listening
    /// chain's application and the headphones.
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
            // The chosen cable may have come or gone.
            self.reassemble();
            self.apply_mic_closing();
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
        let voice_output = self.voice_output();
        if self.voice_to_memory() {
            self.outbound.sync_source_only(
                self.deps.devices.as_ref(),
                microphone.as_ref(),
                &mut self.events,
            );
        } else {
            match &voice_output {
                Some((output, missing)) => self.outbound.sync_streams_to(
                    self.deps.devices.as_ref(),
                    None,
                    microphone.as_ref(),
                    output.as_ref(),
                    *missing,
                    &mut self.events,
                ),
                None => self.outbound.close_streams(),
            }
        }
        self.sync_inbound_streams(headphones.as_ref());
        self.publish_devices_in_use(
            microphone.as_ref(),
            voice_output.and_then(|(output, _)| output),
            headphones,
        );
        self.restore_pending_volumes();
        // Scanning and opening hold this thread up: an output may have run
        // dry meanwhile, in either direction.
        for direction in [&mut self.outbound, &mut self.inbound] {
            direction.state_mut().connection_mut().excuse_next_stall();
        }
    }

    /// Publishes the devices the chains of the mode use, by name.
    fn publish_devices_in_use(
        &mut self,
        microphone: Option<&SourceTarget>,
        voice_output: Option<DeviceId>,
        headphones: Option<DeviceId>,
    ) {
        let devices = &self.snapshot.devices;
        let voice = self.assembly.voice.is_some();
        let microphone = match microphone {
            Some(SourceTarget::Device(id)) if voice => used_device(&devices.capture, Some(id)),
            _ => None,
        };
        let listen = self.assembly.listen.is_some();
        let in_use = DevicesInUse {
            microphone,
            voice_output: used_device(&devices.render, voice_output.as_ref()),
            listen_output: listen
                .then(|| used_device(&devices.render, headphones.as_ref()))
                .flatten(),
        };
        if in_use != self.snapshot.devices.in_use {
            self.snapshot.devices.in_use = in_use;
            self.changed = true;
        }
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
        self.snapshot.people_voices = people_voices(&settings, &self.deps.people_voices);
        self.snapshot.settings = settings.clone();
        self.reassemble();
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
