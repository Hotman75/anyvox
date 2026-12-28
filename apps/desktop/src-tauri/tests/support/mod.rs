//! The shell's Tauri-free half around an engine running on fakes: fake
//! microphone and cable (testkit), the real Gemini client pointed at the
//! local fake server, in-memory stores, and a sink recording what the
//! bridge would send to the window.

#![allow(dead_code, reason = "shared by several test files")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_core::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::config::pricing::PriceList;
use anyvox_core::config::settings::Settings;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::worker::{self, EngineWorker};
use anyvox_core::ports::active_key::{ActiveKeyCell, ActiveKeyStore};
use anyvox_core::ports::app_volume::NoAppVolume;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceKind};
use anyvox_core::ports::virtual_mic::VirtualMicStatus;
use anyvox_core::ports::volume_restore::NoVolumeRestore;
use anyvox_core::session::policy::Policy;
use anyvox_desktop::bridge::text_log::TextLog;
use anyvox_desktop::bridge::{self, UiSink};
use anyvox_desktop::dto::envelope::DirectionEnvelopeDto;
use anyvox_desktop::dto::event::EventDto;
use anyvox_desktop::dto::levels::LevelsDto;
use anyvox_desktop::dto::text_line::TextLineDto;
use anyvox_desktop::shell::Shell;
use anyvox_fake_gemini::{FakeConfig, FakeGemini, Scenario};
use anyvox_gemini::{Endpoint, GeminiConnector};
use anyvox_testkit::fake_calendar::FakeCalendar;
use anyvox_testkit::fake_devices::{FakeDevices, FakeDevicesHandle, device};
use anyvox_testkit::memory_secrets::MemorySecretStore;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::signals;
use tokio::runtime::Runtime;

/// Key the fake server accepts. Distinctive, so tests can check it never
/// shows up in what the bridge sends.
pub const KEY: &str = "bridge-test-key-5f1c9a";

/// Microphone identifier.
pub const MIC: &str = "mic";
/// Playback end of the virtual cable.
pub const CABLE: &str = "cable";

/// What the bridge delivered, with the instant of each level frame, and the
/// sound trace batches.
#[derive(Debug, Default)]
pub struct RecordingSink {
    events: Mutex<Vec<EventDto>>,
    levels: Mutex<Vec<(Instant, LevelsDto)>>,
    envelopes: Mutex<Vec<DirectionEnvelopeDto>>,
    texts: Mutex<Vec<TextLineDto>>,
}

impl UiSink for RecordingSink {
    fn event(&self, event: &EventDto) {
        lock(&self.events).push(event.clone());
    }

    fn levels(&self, levels: &LevelsDto) {
        lock(&self.levels).push((Instant::now(), *levels));
    }

    fn envelope(&self, envelope: &DirectionEnvelopeDto) {
        lock(&self.envelopes).push(envelope.clone());
    }

    fn text(&self, line: &TextLineDto) {
        lock(&self.texts).push(line.clone());
    }
}

impl RecordingSink {
    /// Events delivered so far.
    pub fn events(&self) -> Vec<EventDto> {
        lock(&self.events).clone()
    }

    /// Instants of the level frames delivered so far.
    pub fn level_times(&self) -> Vec<Instant> {
        lock(&self.levels).iter().map(|(at, _)| *at).collect()
    }

    /// Forgets the level frames and sound trace batches delivered so far.
    pub fn clear_levels(&self) {
        lock(&self.levels).clear();
        lock(&self.envelopes).clear();
    }

    /// Lines of text delivered so far.
    pub fn texts(&self) -> Vec<TextLineDto> {
        lock(&self.texts).clone()
    }

    /// Sound trace batches delivered so far.
    pub fn envelopes(&self) -> Vec<DirectionEnvelopeDto> {
        lock(&self.envelopes).clone()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Engine, bridge and fakes, alive together.
pub struct Rig {
    pub shell: Shell,
    pub sink: Arc<RecordingSink>,
    /// The lines the text panel reads when it opens.
    pub text: Arc<TextLog>,
    pub devices: FakeDevicesHandle,
    /// The credential store the engine writes to (clones share it).
    pub secrets: MemorySecretStore,
    worker: Option<EngineWorker>,
    bridge: Option<JoinHandle<()>>,
    fake: Option<FakeGemini>,
    runtime: Runtime,
}

/// Whether the rig starts with the key stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Stored,
    Missing,
}

impl Rig {
    /// Microphone and cable present, languages fr ⇄ en chosen,
    /// consent notice accepted.
    pub fn start(key: Key) -> Self {
        Self::start_with_usage(key, MemoryUsageStore::new())
    }

    /// As [`Rig::start`] with the key stored, against `scenario`.
    pub fn start_with_scenario(scenario: Scenario) -> Self {
        Self::start_with(Key::Stored, MemoryUsageStore::new(), scenario)
    }

    /// As [`Rig::start`], with the totals `usage` holds.
    pub fn start_with_usage(key: Key, usage: MemoryUsageStore) -> Self {
        Self::start_with(key, usage, Scenario::normal())
    }

    fn start_with(key: Key, usage: MemoryUsageStore, scenario: Scenario) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let fake = runtime
            .block_on(FakeGemini::start(
                FakeConfig::new(KEY).with_scenario(scenario),
            ))
            .expect("fake server");
        let endpoint = Endpoint::new(fake.ws_url(), fake.voices_url()).expect("endpoint");
        let secrets = Arc::new(match key {
            Key::Stored => MemorySecretStore::with_key(KEY).expect("valid key"),
            Key::Missing => MemorySecretStore::new(),
        });
        let stored = MemorySecretStore::clone(&secrets);
        // As in the application: the client reads the key in use.
        let active_key = ActiveKeyCell::default();
        let in_use = Arc::new(ActiveKeyStore::new(secrets.clone(), active_key.clone()));
        let connector =
            GeminiConnector::new(runtime.handle().clone(), in_use).with_endpoint(endpoint);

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
        let settings = Settings {
            languages: Some(LanguagePair {
                mine: LanguageCode::new("fr").expect("code"),
                theirs: LanguageCode::new("en").expect("code"),
            }),
            call_scope: CallScope::Both,
            consent_accepted: true,
            ..Settings::default()
        };
        let deps = EngineDeps {
            clock: Arc::new(MonotonicClock::new()),
            connector: Arc::new(connector),
            devices: catalog.clone(),
            apps: catalog.clone(),
            virtual_mic: catalog,
            keys: secrets,
            active_key,
            settings: Arc::new(MemorySettingsStore::with(settings)),
            app_volume: Arc::new(NoAppVolume),
            volume_restore: Arc::new(NoVolumeRestore),
            usage: Arc::new(usage),
            calendar: Arc::new(FakeCalendar::new(
                LocalDate::new(2026, 11, 15).expect("date"),
            )),
            pricing: PriceList::default(),
        };
        let (handle, events, worker) = worker::spawn(deps, Policy::default()).expect("engine");
        let shell = Shell::new(handle);
        let sink = Arc::new(RecordingSink::default());
        let text = Arc::new(TextLog::default());
        let bridge = bridge::spawn(events, sink.clone(), shell.levels().clone(), text.clone())
            .expect("bridge");
        Self {
            shell,
            sink,
            text,
            devices,
            secrets: stored,
            worker: Some(worker),
            bridge: Some(bridge),
            fake: Some(fake),
            runtime,
        }
    }

    /// Stops the engine and returns how long the bridge took to end.
    pub fn stop_engine(&mut self) -> Duration {
        let start = Instant::now();
        drop(self.worker.take());
        if let Some(bridge) = self.bridge.take() {
            bridge.join().expect("bridge thread");
        }
        start.elapsed()
    }

    /// Connections the fake server received so far.
    pub fn connections(&self) -> usize {
        self.fake
            .as_ref()
            .map_or(0, |fake| fake.recorder().connections().len())
    }

    /// Feeds speech-like audio to the microphone at real-time pace, in the
    /// background, until the returned feeder is stopped.
    pub fn speak(&self) -> Feeder {
        let mic = self
            .devices
            .capture(&DeviceId::new(MIC))
            .expect("microphone opened");
        let stop = Arc::new(AtomicBool::new(false));
        let speech = signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(10), 3);
        let thread = {
            let stop = stop.clone();
            thread::spawn(move || {
                let mut next = Instant::now();
                for block in speech.chunks(BLOCK_SAMPLES).cycle() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    mic.push(block);
                    next += BLOCK_DURATION;
                    thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            })
        };
        Feeder {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.stop_engine();
        // Stop the server's tasks from within their runtime.
        let _guard = self.runtime.enter();
        self.fake = None;
    }
}

/// Background microphone feed; stops when dropped.
pub struct Feeder {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Feeder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Waits up to `timeout` for `condition`; returns whether it held.
pub fn wait_for(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}
