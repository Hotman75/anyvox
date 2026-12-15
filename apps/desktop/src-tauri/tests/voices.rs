//! Prebuilt voices: the list kept per key, the choice checked against it,
//! and the preview played to the headphones only.

mod support;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyvox_core::config::voice_info::VoiceInfo;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceKind};
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::usage_store::UsageRecord;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_desktop::commands::{api_key, devices, settings, spending, voices as commands};
use anyvox_desktop::dto::api_keys::KeySlotDto;
use anyvox_desktop::dto::settings::VoiceDto;
use anyvox_desktop::dto::state::DirectionDto;
use anyvox_desktop::error::ShellError;
use anyvox_desktop::shell::Shell;
use anyvox_desktop::voices::Voices;
use anyvox_desktop::voices::output::PreviewOutput;
use anyvox_store::voice_sentences_file;
use anyvox_testkit::fake_devices::device;
use anyvox_testkit::fake_sink::{FakeSink, FakeSinkHandle};
use anyvox_testkit::memory_usage::MemoryUsageStore;
use support::{CABLE, KEY, Key, Rig, wait_for};

const WAIT: Duration = Duration::from_secs(5);
const HEADPHONES: &str = "headphones";
const KNOWN: &str = "known";
const OTHER: &str = "other";

fn code(code: ErrorCode) -> ShellError {
    ShellError::Engine(code)
}

/// Lists [`KNOWN`] and [`OTHER`], or fails.
#[derive(Default)]
struct FakeCatalog {
    requests: AtomicUsize,
    failing: AtomicBool,
}

impl VoiceCatalog for FakeCatalog {
    fn list_prebuilt(&self) -> Result<Vec<VoiceName>, ErrorCode> {
        unreachable!("the descriptions are asked for")
    }

    fn list_voices(&self) -> Result<Vec<VoiceInfo>, ErrorCode> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        if self.failing.load(Ordering::SeqCst) {
            return Err(ErrorCode::Network);
        }
        let voice = |name| VoiceInfo::named(VoiceName::new(name).unwrap());
        Ok(vec![voice(KNOWN), voice(OTHER)])
    }
}

/// Keeps what it was asked to say; answers one second of sound.
#[derive(Default)]
struct FakeSpeaker(Mutex<Vec<(String, String)>>);

impl FakeSpeaker {
    fn said(&self) -> Vec<(String, String)> {
        self.0.lock().unwrap().clone()
    }
}

impl VoicePreview for FakeSpeaker {
    fn speak(&self, voice: &VoiceName, text: &str) -> Result<Vec<i16>, ErrorCode> {
        let said = (voice.as_str().to_owned(), text.to_owned());
        self.0.lock().unwrap().push(said);
        Ok(vec![8_192; 24_000])
    }
}

/// Keeps every endpoint opened. Plays at once, or never when `stuck`.
#[derive(Default)]
struct FakeOutput {
    opened: Mutex<Vec<(DeviceId, FakeSinkHandle)>>,
    stuck: AtomicBool,
}

impl FakeOutput {
    fn devices(&self) -> Vec<DeviceId> {
        let opened = self.opened.lock().unwrap();
        opened.iter().map(|(id, _)| id.clone()).collect()
    }

    fn written(&self, index: usize) -> u64 {
        self.opened.lock().unwrap()[index].1.written_count()
    }
}

impl PreviewOutput for FakeOutput {
    fn open(&self, device: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode> {
        let (sink, handle) = FakeSink::new(9_600);
        self.opened
            .lock()
            .unwrap()
            .push((device.clone(), handle.clone()));
        if !self.stuck.load(Ordering::SeqCst) {
            thread::spawn(move || {
                for _ in 0..400 {
                    handle.play(9_600);
                    thread::sleep(Duration::from_millis(5));
                }
            });
        }
        Ok(Box::new(sink))
    }
}

/// The voices over fakes, and the fakes.
struct Fakes {
    voices: Voices,
    catalog: Arc<FakeCatalog>,
    speaker: Arc<FakeSpeaker>,
    output: Arc<FakeOutput>,
}

impl Fakes {
    fn new() -> Self {
        let catalog = Arc::new(FakeCatalog::default());
        let speaker = Arc::new(FakeSpeaker::default());
        let output = Arc::new(FakeOutput::default());
        Self {
            voices: Voices::new(
                catalog.clone(),
                speaker.clone(),
                output.clone(),
                voice_sentences_file::embedded().unwrap(),
            ),
            catalog,
            speaker,
            output,
        }
    }

    fn requests(&self) -> usize {
        self.catalog.requests.load(Ordering::SeqCst)
    }

    fn play(&self, shell: &Shell, direction: DirectionDto, voice: &str) -> Result<(), ShellError> {
        let ticket = self.voices.begin_preview();
        commands::play_voice_preview(shell, &self.voices, ticket, direction, voice.to_owned())
    }
}

fn add_headphones(rig: &Rig) {
    rig.devices.add_device(device(
        HEADPHONES,
        DeviceFlow::Render,
        DeviceKind::Physical,
        true,
    ));
    assert!(wait_for(WAIT, || {
        let devices = rig.shell.engine().snapshot().devices;
        devices.render.iter().any(|d| d.id.as_str() == HEADPHONES)
    }));
}

#[test]
fn the_list_is_loaded_once_per_key() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    for _ in 0..2 {
        let list = commands::voice_list(&rig.shell, &fakes.voices).unwrap();
        assert_eq!(list[0].name, KNOWN);
    }
    assert_eq!(fakes.requests(), 1);
    api_key::set_api_key(&rig.shell, KeySlotDto::Free, KEY.to_owned()).unwrap();
    commands::voice_list(&rig.shell, &fakes.voices).unwrap();
    assert_eq!(fakes.requests(), 2);
}

#[test]
fn without_a_key_nothing_is_asked() {
    let rig = Rig::start(Key::Missing);
    let fakes = Fakes::new();
    let list = commands::voice_list(&rig.shell, &fakes.voices);
    assert_eq!(list, Err(code(ErrorCode::ApiKeyMissing)));
    assert_eq!(fakes.requests(), 0);
}

#[test]
fn a_failed_list_is_asked_again() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    fakes.catalog.failing.store(true, Ordering::SeqCst);
    let failed = commands::voice_list(&rig.shell, &fakes.voices);
    assert_eq!(failed, Err(code(ErrorCode::Network)));
    fakes.catalog.failing.store(false, Ordering::SeqCst);
    assert!(commands::voice_list(&rig.shell, &fakes.voices).is_ok());
}

#[test]
fn only_a_listed_voice_is_chosen() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    let choose = |name: &str| {
        let voice = VoiceDto::Prebuilt {
            name: name.to_owned(),
        };
        commands::set_voice(&rig.shell, &fakes.voices, DirectionDto::Outbound, voice)
    };
    let chosen = || rig.shell.engine().snapshot().settings.voice_outbound;
    assert_eq!(choose("made-up"), Err(code(ErrorCode::VoiceUnknown)));
    assert_eq!(choose(" "), Err(ShellError::InvalidArgument));
    assert_eq!(chosen(), VoiceChoice::Reproduced);
    choose(KNOWN).unwrap();
    let known = VoiceChoice::Prebuilt(VoiceName::new(KNOWN).unwrap());
    assert!(wait_for(WAIT, || chosen() == known));
}

#[test]
fn the_reproduced_voice_needs_no_list() {
    let rig = Rig::start(Key::Missing);
    let fakes = Fakes::new();
    commands::set_voice(
        &rig.shell,
        &fakes.voices,
        DirectionDto::Inbound,
        VoiceDto::Reproduced,
    )
    .unwrap();
    assert_eq!(fakes.requests(), 0);
}

#[test]
fn a_preview_plays_whole_in_the_headphones_and_is_kept() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    fakes
        .play(&rig.shell, DirectionDto::Outbound, KNOWN)
        .unwrap();
    fakes
        .play(&rig.shell, DirectionDto::Outbound, KNOWN)
        .unwrap();
    let sentences = voice_sentences_file::embedded().unwrap();
    let said = |language| {
        let (_, sentence) = sentences.pick(Some(language));
        (KNOWN.to_owned(), sentence.to_owned())
    };
    assert_eq!(fakes.speaker.said(), [said("en")]);
    assert!(fakes.output.written(0) >= 48_000);
    // What the user hears is in their own language.
    fakes
        .play(&rig.shell, DirectionDto::Inbound, KNOWN)
        .unwrap();
    assert_eq!(fakes.speaker.said(), [said("en"), said("fr")]);
    let headphones = DeviceId::new(HEADPHONES);
    assert!(fakes.output.devices().iter().all(|id| *id == headphones));
}

#[test]
fn a_preview_never_goes_to_the_virtual_microphone() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    devices::select_headphones(&rig.shell, Some(CABLE.to_owned())).unwrap();
    assert!(wait_for(WAIT, || {
        let chosen = rig.shell.engine().snapshot().settings.headphones;
        chosen == Some(DeviceId::new(CABLE))
    }));
    let played = fakes.play(&rig.shell, DirectionDto::Outbound, KNOWN);
    assert_eq!(played, Err(code(ErrorCode::DeviceNotFound)));
    assert!(fakes.output.devices().is_empty());
    // Nothing consumed either.
    assert!(fakes.speaker.said().is_empty());
}

#[test]
fn an_unknown_voice_is_not_spoken() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    let played = fakes.play(&rig.shell, DirectionDto::Outbound, "made-up");
    assert_eq!(played, Err(code(ErrorCode::VoiceUnknown)));
    assert!(fakes.speaker.said().is_empty());
}

#[test]
fn stopping_or_playing_another_ends_the_preview() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    fakes.output.stuck.store(true, Ordering::SeqCst);
    thread::scope(|scope| {
        let first = scope.spawn(|| fakes.play(&rig.shell, DirectionDto::Outbound, KNOWN));
        assert!(wait_for(WAIT, || fakes.output.devices().len() == 1));
        let second = scope.spawn(|| fakes.play(&rig.shell, DirectionDto::Outbound, OTHER));
        assert_eq!(first.join().unwrap(), Ok(()));
        assert!(wait_for(WAIT, || fakes.output.devices().len() == 2));
        fakes.voices.stop_preview();
        assert_eq!(second.join().unwrap(), Ok(()));
    });
}

#[test]
fn a_turn_already_over_asks_for_nothing() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    let ticket = fakes.voices.begin_preview();
    fakes.voices.stop_preview();
    let played = commands::play_voice_preview(
        &rig.shell,
        &fakes.voices,
        ticket,
        DirectionDto::Outbound,
        KNOWN.to_owned(),
    );
    assert_eq!(played, Ok(()));
    assert!(fakes.speaker.said().is_empty());
    assert!(fakes.output.devices().is_empty());
}

#[test]
fn a_spent_cap_refuses_the_preview_on_a_paid_key_when_it_stops_spending() {
    let mut record = UsageRecord::starting(LocalDate::new(2026, 11, 15).unwrap());
    record.month.cost = UsdMicros(2_000_000);
    let rig = Rig::start_with_usage(Key::Stored, MemoryUsageStore::with(record));
    add_headphones(&rig);
    let fakes = Fakes::new();
    settings::set_monthly_cap(&rig.shell, Some(1_000_000)).unwrap();
    assert!(wait_for(WAIT, || {
        let cap = rig.shell.engine().snapshot().settings.monthly_cap;
        cap == Some(UsdMicros(1_000_000))
    }));
    // The free key in use spends nothing.
    fakes
        .play(&rig.shell, DirectionDto::Outbound, KNOWN)
        .unwrap();
    api_key::set_api_key(&rig.shell, KeySlotDto::Paid, KEY.to_owned()).unwrap();
    api_key::select_api_key(&rig.shell, KeySlotDto::Paid).unwrap();
    let stop_at_cap = |stop: bool| {
        spending::set_stop_at_cap(&rig.shell, stop).unwrap();
        assert!(wait_for(WAIT, || {
            rig.shell.engine().snapshot().settings.stop_at_cap == stop
        }));
    };
    stop_at_cap(true);
    let played = fakes.play(&rig.shell, DirectionDto::Outbound, OTHER);
    assert_eq!(played, Err(code(ErrorCode::BudgetReached)));
    assert_eq!(fakes.speaker.said().len(), 1);
    // The cap only warns.
    stop_at_cap(false);
    fakes
        .play(&rig.shell, DirectionDto::Outbound, OTHER)
        .unwrap();
    assert_eq!(fakes.speaker.said().len(), 2);
}
