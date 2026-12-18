//! Engine driven on fake time: fake microphone and cable, fake translation
//! service that answers each chunk with a tone, in-memory stores.
//!
//! Every step is one 10 ms block: the clock moves, the microphone receives
//! the block, the engine ticks, then the cable plays one block.

#![allow(dead_code, reason = "shared by several test files")]

pub mod listen;
pub mod people;
pub mod separated;
pub mod speak;
pub mod try_voice;
pub mod two_way;

use std::sync::Arc;
use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::EngineSnapshot;
use anyvox_core::audio::convert::f32_to_pcm16;
use anyvox_core::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES, DOWNLINK_SAMPLE_RATE};
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::config::pricing::PriceList;
use anyvox_core::config::settings::Settings;
use anyvox_core::engine::engine::{Engine, EngineDeps};
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::ports::active_key::ActiveKeyCell;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::clock::{Clock, MonotonicClock, Timestamp};
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceKind};
use anyvox_core::ports::separator::NoSeparation;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::ports::virtual_mic::VirtualMicStatus;
use anyvox_core::ports::voice_print::NoVoicePrints;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_app_volume::FakeAppVolume;
use anyvox_testkit::fake_calendar::FakeCalendar;
use anyvox_testkit::fake_clock::FakeClock;
use anyvox_testkit::fake_devices::{FakeDevices, FakeDevicesHandle, device};
use anyvox_testkit::fake_separation::FakeSeparation;
use anyvox_testkit::fake_session::{FakeConnector, FakeConnectorHandle, OpenBehavior};
use anyvox_testkit::fake_sink::{FakeSinkHandle, Recording};
use anyvox_testkit::fake_voice_prints::FakeVoicePrints;
use anyvox_testkit::memory_secrets::MemorySecretStore;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::memory_volume_restore::MemoryVolumeRestore;
use anyvox_testkit::signals;

/// Microphone identifier.
pub const MIC: &str = "mic";
/// Playback end of the virtual cable.
pub const CABLE: &str = "cable";
/// Physical headphones, added by [`Harness::add_headphones`].
pub const HEADPHONES: &str = "headphones";

/// Engine and the fakes around it.
pub struct Harness {
    pub clock: FakeClock,
    pub engine: Engine,
    pub service: FakeConnectorHandle,
    pub devices: FakeDevicesHandle,
    pub settings: MemorySettingsStore,
    pub secrets: MemorySecretStore,
    /// Volumes of the applications ("listen" mode).
    pub app_volume: FakeAppVolume,
    /// Journal of the listened application's own volume.
    pub volume_restore: MemoryVolumeRestore,
    /// Saved usage totals.
    pub usage: MemoryUsageStore,
    /// Local date.
    pub calendar: FakeCalendar,
    /// Separation of two voices.
    pub separation: FakeSeparation,
    /// Who speaks, for a voice per person.
    pub voice_prints: FakeVoicePrints,
    /// Slot in use, as the connector would read it.
    pub active_key: ActiveKeyCell,
    pub events: Vec<EngineEvent>,
    /// Steps run so far.
    pub steps: u64,
    /// Captured audio not yet handed to the microphone ([`Harness::step_late`]).
    late: Vec<f32>,
}

/// Settings with a language pair chosen.
pub fn settings_with_languages() -> Settings {
    Settings {
        languages: Some(LanguagePair {
            mine: LanguageCode::new("fr").expect("valid code"),
            theirs: LanguageCode::new("en").expect("valid code"),
        }),
        ..Settings::default()
    }
}

/// Day the tests run on.
pub fn test_date() -> LocalDate {
    LocalDate::new(2026, 11, 15).expect("valid date")
}

/// Round prices: one micro-dollar per input token, two per output token.
pub fn test_prices() -> PriceList {
    PriceList {
        retrieved: "2026-11-01".to_owned(),
        input_per_million: UsdMicros(1_000_000),
        output_per_million: UsdMicros(2_000_000),
        free_input_tokens_per_minute: 1_000,
    }
}

impl Harness {
    /// Microphone, cable and key present, languages chosen, sessions ready
    /// as soon as opened.
    pub fn new() -> Self {
        Self::with_policy(Policy::default())
    }

    /// Like [`Harness::new`] with another session policy.
    pub fn with_policy(policy: Policy) -> Self {
        Self::with_settings(policy, settings_with_languages())
    }

    /// Like [`Harness::new`] with another policy and saved settings.
    pub fn with_settings(policy: Policy, saved: Settings) -> Self {
        Self::with_stores(
            policy,
            saved,
            MemorySecretStore::with_key("test-key").expect("valid key"),
        )
    }

    /// Like [`Harness::new`] with another policy, saved settings and keys.
    pub fn with_stores(policy: Policy, saved: Settings, secrets: MemorySecretStore) -> Self {
        Self::with_store_handles(policy, MemorySettingsStore::with(saved), secrets)
    }

    /// Like [`Harness::with_stores`] on a settings store prepared by the
    /// test (one that fails, for instance).
    pub fn with_store_handles(
        policy: Policy,
        settings: MemorySettingsStore,
        secrets: MemorySecretStore,
    ) -> Self {
        Self::build(policy, settings, secrets, Recording::All)
    }

    /// Like [`Harness::with_settings`], the sinks keeping only `recording`
    /// (counters only for long runs).
    pub fn with_recording(policy: Policy, saved: Settings, recording: Recording) -> Self {
        Self::build(
            policy,
            MemorySettingsStore::with(saved),
            MemorySecretStore::with_key("test-key").expect("valid key"),
            recording,
        )
    }

    /// Like [`Harness::with_stores`] on a usage store and a calendar
    /// prepared by the test.
    pub fn with_usage(
        saved: Settings,
        secrets: MemorySecretStore,
        usage: MemoryUsageStore,
        calendar: FakeCalendar,
    ) -> Self {
        Self::build_with_volumes(
            Policy::default(),
            MemorySettingsStore::with(saved),
            secrets,
            Recording::All,
            (FakeAppVolume::new(), MemoryVolumeRestore::new()),
            (usage, calendar),
        )
    }

    fn build(
        policy: Policy,
        settings: MemorySettingsStore,
        secrets: MemorySecretStore,
        recording: Recording,
    ) -> Self {
        Self::build_with_volumes(
            policy,
            settings,
            secrets,
            recording,
            (FakeAppVolume::new(), MemoryVolumeRestore::new()),
            (MemoryUsageStore::new(), FakeCalendar::new(test_date())),
        )
    }

    /// Like [`Harness::with_settings`] on application volumes and a volume
    /// journal prepared by the test (a crash left behind, for instance).
    pub fn with_volumes(
        policy: Policy,
        saved: Settings,
        app_volume: FakeAppVolume,
        volume_restore: MemoryVolumeRestore,
    ) -> Self {
        Self::build_with_volumes(
            policy,
            MemorySettingsStore::with(saved),
            MemorySecretStore::with_key("test-key").expect("valid key"),
            Recording::All,
            (app_volume, volume_restore),
            (MemoryUsageStore::new(), FakeCalendar::new(test_date())),
        )
    }

    fn build_with_volumes(
        policy: Policy,
        settings: MemorySettingsStore,
        secrets: MemorySecretStore,
        recording: Recording,
        (app_volume, volume_restore): (FakeAppVolume, MemoryVolumeRestore),
        (usage, calendar): (MemoryUsageStore, FakeCalendar),
    ) -> Self {
        let clock = FakeClock::new();
        let (connector, service) = FakeConnector::with_clock(clock.clone());
        service.set_open_behavior(OpenBehavior::Ready);
        let (catalog, devices) = FakeDevices::new();
        devices.set_sink_recording(recording);
        devices.add_device(device(MIC, DeviceFlow::Capture, DeviceKind::Physical, true));
        devices.add_device(device(
            CABLE,
            DeviceFlow::Render,
            DeviceKind::Virtual,
            false,
        ));
        devices.set_virtual_mic(VirtualMicStatus::Ready {
            render_device: DeviceId::new(CABLE),
            is_default_microphone: false,
        });
        let catalog = Arc::new(catalog);
        let active_key = ActiveKeyCell::default();
        let separation = FakeSeparation::new();
        let voice_prints = FakeVoicePrints::new();
        let deps = EngineDeps {
            clock: Arc::new(clock.clone()),
            connector: Arc::new(connector),
            devices: catalog.clone(),
            apps: catalog.clone(),
            virtual_mic: catalog,
            keys: Arc::new(secrets.clone()),
            active_key: active_key.clone(),
            settings: Arc::new(settings.clone()),
            app_volume: Arc::new(app_volume.clone()),
            volume_restore: Arc::new(volume_restore.clone()),
            usage: Arc::new(usage.clone()),
            calendar: Arc::new(calendar.clone()),
            pricing: test_prices(),
            separation: Arc::new(separation.clone()),
            voice_prints: Arc::new(voice_prints.clone()),
            people_voices: people::voices(),
        };
        let engine = Engine::new(deps, policy);
        let mut harness = Self {
            clock,
            engine,
            service,
            devices,
            settings,
            secrets,
            app_volume,
            volume_restore,
            usage,
            calendar,
            separation,
            voice_prints,
            active_key,
            events: Vec::new(),
            steps: 0,
            late: Vec::new(),
        };
        harness.drain_events();
        harness
    }

    /// Current time.
    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Sends a command and collects the events it caused.
    pub fn command(&mut self, command: EngineCommand) {
        self.engine.handle(command);
        self.engine.send_replies();
        self.drain_events();
    }

    /// Runs one step with `block` on the microphone.
    pub fn step(&mut self, block: &[f32]) {
        self.clock.advance(BLOCK_DURATION);
        if let Some(mic) = self.devices.capture(&DeviceId::new(MIC)) {
            mic.push(block);
        }
        self.engine.tick();
        if let Some(cable) = self.cable() {
            cable.play(BLOCK_SAMPLES);
        }
        if let Some(headphones) = self.headphones() {
            headphones.play(BLOCK_SAMPLES);
        }
        self.drain_events();
        self.steps += 1;
    }

    /// Runs one step capturing `block`, but hands the microphone's blocks
    /// over only once `burst` of them are waiting (a late driver): the
    /// engine reads them together, the first ones behind time.
    pub fn step_late(&mut self, block: &[f32], burst: usize) {
        self.late.extend_from_slice(block);
        if self.late.len() >= burst.max(1) * BLOCK_SAMPLES {
            let ready = std::mem::take(&mut self.late);
            self.step(&ready);
        } else {
            self.step(&[]);
        }
    }

    /// Runs `signal` through the microphone, one block per step, calling
    /// `each` before every step.
    pub fn run_with(&mut self, signal: &[f32], mut each: impl FnMut(&mut Self)) {
        for block in signal.chunks(BLOCK_SAMPLES) {
            each(self);
            self.step(block);
        }
    }

    /// Runs `signal` through the microphone.
    pub fn run(&mut self, signal: &[f32]) {
        self.run_with(signal, |_| {});
    }

    /// Latest cable stream.
    pub fn cable(&self) -> Option<FakeSinkHandle> {
        self.devices.render(&DeviceId::new(CABLE))
    }

    /// Adds physical headphones, the default playback endpoint.
    pub fn add_headphones(&mut self) {
        self.devices.add_device(device(
            HEADPHONES,
            DeviceFlow::Render,
            DeviceKind::Physical,
            true,
        ));
    }

    /// Latest headphones stream.
    pub fn headphones(&self) -> Option<FakeSinkHandle> {
        self.devices.render(&DeviceId::new(HEADPHONES))
    }

    /// Everything the headphones played so far.
    pub fn heard(&self) -> Vec<f32> {
        self.headphones().map(|c| c.played()).unwrap_or_default()
    }

    /// Everything the cable played so far.
    pub fn played(&self) -> Vec<f32> {
        self.cable().map(|c| c.played()).unwrap_or_default()
    }

    /// The engine's snapshot.
    pub fn snapshot(&self) -> &EngineSnapshot {
        self.engine.snapshot()
    }

    fn drain_events(&mut self) {
        while let Some(event) = self.engine.next_event() {
            self.events.push(event);
        }
    }
}

/// Fake translation: answers every chunk a session received with a tone
/// (or, with `speech`, a piece of a speech-like voice) of the same length,
/// `delay` later, at an amplitude chosen per session.
pub struct Echo {
    pub delay: Duration,
    /// Amplitude of the answers of session `n` (0-based), the last one
    /// repeating.
    pub amplitudes: Vec<f32>,
    /// Whether quiet chunks get a tone too (otherwise zeros, as the service
    /// answers silence).
    pub answer_silence: bool,
    /// Answers still due when a session's audio stream ends are held back
    /// until this long after the end (a service finishing its last
    /// sentence late).
    pub final_delay: Option<Duration>,
    /// A service that translates only while it receives audio (an
    /// unconfirmed hypothesis). Answers still due when a session's audio stream ends are
    /// never sent; those with sound are counted in `starved`.
    pub starve_on_end: bool,
    /// Answers with sound dropped by `starve_on_end`.
    pub starved: usize,
    /// Answers refused because their session was already closed.
    pub lost: usize,
    /// Of `lost`, the answers that had sound (a session fed silence to
    /// the end of its drain loses only the answers of zeros to it).
    pub lost_sound: usize,
    /// Answers with a speech-like voice (syllables, pauses, varying pitch)
    /// instead of a steady tone, as a real translation sounds.
    pub speech: bool,
    voice: Vec<f32>,
    voice_at: usize,
    queue: Vec<(Timestamp, usize, Vec<i16>)>,
    ends_seen: Vec<usize>,
}

impl Echo {
    pub fn new(delay: Duration, amplitudes: Vec<f32>) -> Self {
        Self {
            delay,
            amplitudes,
            answer_silence: true,
            final_delay: None,
            starve_on_end: false,
            starved: 0,
            lost: 0,
            lost_sound: 0,
            speech: false,
            voice: Vec::new(),
            voice_at: 0,
            queue: Vec::new(),
            ends_seen: Vec::new(),
        }
    }

    /// The next `duration` of the speech-like voice, peaking near
    /// `amplitude` (PCM16 at 24 kHz).
    fn voice_piece(&mut self, amplitude: f32, duration: Duration) -> Vec<i16> {
        if self.voice.is_empty() {
            self.voice = signals::speech_like(DOWNLINK_SAMPLE_RATE, Duration::from_secs(60), 21);
        }
        let len = signals::silence(DOWNLINK_SAMPLE_RATE, duration).len();
        let piece: Vec<f32> = (0..len)
            .map(|i| 2.0 * amplitude * self.voice[(self.voice_at + i) % self.voice.len()])
            .collect();
        self.voice_at = (self.voice_at + len) % self.voice.len();
        let mut pcm = vec![0_i16; len];
        f32_to_pcm16(&piece, &mut pcm);
        pcm
    }

    /// Collects new chunks and sends the answers that are due, oldest first.
    pub fn serve(&mut self, harness: &Harness) {
        let now = harness.now();
        let sessions = harness.service.sessions();
        self.ends_seen.resize(sessions.len(), 0);
        for (index, session) in sessions.iter().enumerate() {
            for chunk in session.take_pending() {
                let amplitude = self.amplitudes[index.min(self.amplitudes.len() - 1)];
                let quiet = chunk.samples.iter().all(|s| s.unsigned_abs() < 300);
                let answer = if quiet && !self.answer_silence {
                    vec![0; tone(amplitude, Duration::from_millis(100)).len()]
                } else if self.speech {
                    self.voice_piece(amplitude, Duration::from_millis(100))
                } else {
                    tone(amplitude, Duration::from_millis(100))
                };
                self.queue.push((chunk.at + self.delay, index, answer));
            }
            let ends = session.audio_stream_ends();
            if self.starve_on_end && ends.len() > self.ends_seen[index] {
                self.ends_seen[index] = ends.len();
                let end = *ends.last().expect("checked");
                let mut starved = 0;
                self.queue.retain(|(at, owner, pcm)| {
                    let dropped = *owner == index && *at > end;
                    starved += usize::from(dropped && pcm.iter().any(|s| *s != 0));
                    !dropped
                });
                self.starved += starved;
            }
            if let Some(extra) = self.final_delay
                && ends.len() > self.ends_seen[index]
            {
                self.ends_seen[index] = ends.len();
                let end = *ends.last().expect("checked");
                for (at, owner, _) in &mut self.queue {
                    if *owner == index && *at > end {
                        *at = (*at).max(end + extra);
                    }
                }
            }
        }
        self.queue.sort_by_key(|(at, _, _)| *at);
        let due = self
            .queue
            .iter()
            .take_while(|(at, _, _)| *at <= now)
            .count();
        for (_, index, pcm) in self.queue.drain(..due) {
            let sound = pcm.iter().any(|s| *s != 0);
            if !sessions[index].emit(SessionEvent::Audio(pcm)) {
                self.lost += 1;
                self.lost_sound += usize::from(sound);
            }
        }
    }
}

/// A 500 Hz tone as the service sends it (PCM16 at 24 kHz).
pub fn tone(amplitude: f32, duration: Duration) -> Vec<i16> {
    let samples = signals::sine(DOWNLINK_SAMPLE_RATE, 500.0, amplitude, duration);
    let mut pcm = vec![0_i16; samples.len()];
    f32_to_pcm16(&samples, &mut pcm);
    pcm
}

/// Peak of each 10 ms block of `samples`.
pub fn block_peaks(samples: &[f32]) -> Vec<f32> {
    samples
        .chunks(BLOCK_SAMPLES)
        .map(|b| b.iter().fold(0.0_f32, |m, s| m.max(s.abs())))
        .collect()
}

/// Dependencies for the real engine thread ([`anyvox_core::engine::worker`]):
/// monotonic clock, microphone, cable and key present, languages chosen.
pub fn worker_deps() -> (EngineDeps, FakeDevicesHandle, FakeConnectorHandle) {
    let (connector, service) = FakeConnector::new();
    let (catalog, devices) = FakeDevices::new();
    devices.add_device(device(MIC, DeviceFlow::Capture, DeviceKind::Physical, true));
    devices.add_device(device(
        CABLE,
        DeviceFlow::Render,
        DeviceKind::Virtual,
        false,
    ));
    devices.set_virtual_mic(VirtualMicStatus::Ready {
        render_device: DeviceId::new(CABLE),
        is_default_microphone: false,
    });
    let catalog = Arc::new(catalog);
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: Arc::new(connector),
        devices: catalog.clone(),
        apps: catalog.clone(),
        virtual_mic: catalog,
        keys: Arc::new(MemorySecretStore::with_key("test-key").expect("valid")),
        active_key: ActiveKeyCell::default(),
        settings: Arc::new(MemorySettingsStore::with(settings_with_languages())),
        app_volume: Arc::new(FakeAppVolume::new()),
        volume_restore: Arc::new(MemoryVolumeRestore::new()),
        usage: Arc::new(MemoryUsageStore::new()),
        calendar: Arc::new(FakeCalendar::new(test_date())),
        pricing: test_prices(),
        separation: Arc::new(NoSeparation),
        voice_prints: Arc::new(NoVoicePrints),
        people_voices: people::voices(),
    };
    (deps, devices, service)
}
