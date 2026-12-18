//! Prebuilt voices: the list kept per key, the choice checked against it,
//! and the preview played to the headphones only.

mod support;

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::voice_info::VoiceInfo;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::people::MAX_PEOPLE;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceKind};
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::usage_store::UsageRecord;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_desktop::commands::{api_key, devices, settings, spending, voices as commands};
use anyvox_desktop::dto::api_keys::KeySlotDto;
use anyvox_desktop::dto::request::RequestDto;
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

/// Keeps what it was asked to say; answers one second of sound, for
/// [`KNOWN`] only once no longer `holding`.
#[derive(Default)]
struct FakeSpeaker {
    said: Mutex<Vec<(String, String)>>,
    holding: AtomicBool,
}

impl FakeSpeaker {
    fn said(&self) -> Vec<(String, String)> {
        self.said.lock().unwrap().clone()
    }
}

impl VoicePreview for FakeSpeaker {
    fn speak(&self, voice: &VoiceName, text: &str) -> Result<Vec<i16>, ErrorCode> {
        let said = (voice.as_str().to_owned(), text.to_owned());
        self.said.lock().unwrap().push(said);
        if voice.as_str() == KNOWN {
            wait_for(WAIT, || !self.holding.load(Ordering::SeqCst));
        }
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
    asked: AtomicU64,
}

/// What the user asked for in `number`th place.
const fn request(number: u64) -> RequestDto {
    RequestDto { page: 1, number }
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
            asked: AtomicU64::new(0),
        }
    }

    fn requests(&self) -> usize {
        self.catalog.requests.load(Ordering::SeqCst)
    }

    /// The user's next request.
    fn next(&self) -> RequestDto {
        request(self.asked.fetch_add(1, Ordering::SeqCst) + 1)
    }

    fn play(&self, shell: &Shell, direction: DirectionDto, voice: &str) -> Result<(), ShellError> {
        self.play_asked(shell, self.next(), direction, voice, &|| ())
    }

    fn play_asked(
        &self,
        shell: &Shell,
        request: RequestDto,
        direction: DirectionDto,
        voice: &str,
        on_start: &dyn Fn(),
    ) -> Result<(), ShellError> {
        let ticket = self.voices.begin_preview(request);
        let voice = voice.to_owned();
        commands::play_voice_preview(shell, &self.voices, ticket, direction, voice, on_start)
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
fn a_list_loaded_before_the_key_is_written_is_not_kept() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    commands::voice_list(&rig.shell, &fakes.voices).unwrap();
    rig.shell.key_generations().confirm(KeySlot::Free);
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
        let outbound = DirectionDto::Outbound;
        commands::set_voice(&rig.shell, &fakes.voices, fakes.next(), outbound, voice)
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
fn the_voice_chosen_last_stays_whatever_the_arrival() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    let choose = |number, direction, name: &str| {
        let voice = VoiceDto::Prebuilt {
            name: name.to_owned(),
        };
        commands::set_voice(&rig.shell, &fakes.voices, request(number), direction, voice).unwrap();
    };
    choose(3, DirectionDto::Outbound, OTHER);
    choose(2, DirectionDto::Outbound, KNOWN);
    // The other direction has its own order; its change comes last, so the
    // engine has handled the ones before.
    choose(1, DirectionDto::Inbound, KNOWN);
    let voice = |name| VoiceChoice::Prebuilt(VoiceName::new(name).unwrap());
    let settings = || rig.shell.engine().snapshot().settings;
    assert!(wait_for(WAIT, || settings().voice_inbound == voice(KNOWN)));
    assert_eq!(settings().voice_outbound, voice(OTHER));
}

#[test]
fn the_second_voice_is_chosen_apart_from_the_list() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    let choose = |number, name: &str| {
        let voice = VoiceDto::Prebuilt {
            name: name.to_owned(),
        };
        commands::set_second_voice(&rig.shell, &fakes.voices, request(number), voice)
    };
    assert_eq!(choose(1, "made-up"), Err(code(ErrorCode::VoiceUnknown)));
    choose(3, OTHER).unwrap();
    // Asked for before, arrived after.
    choose(2, KNOWN).unwrap();
    settings::set_separate_voices(&rig.shell, true).unwrap();
    let saved = || rig.shell.engine().snapshot().settings;
    assert!(wait_for(WAIT, || saved().separate_voices));
    let other = VoiceChoice::Prebuilt(VoiceName::new(OTHER).unwrap());
    assert_eq!(saved().voice_second, other);
    assert_eq!(saved().voice_inbound, VoiceChoice::Reproduced);
}

#[test]
fn the_voice_of_each_person_has_its_own_order() {
    let rig = Rig::start(Key::Stored);
    let fakes = Fakes::new();
    let choose = |number, person, name: Option<&str>| {
        let voice = name.map(|name| VoiceDto::Prebuilt {
            name: name.to_owned(),
        });
        commands::set_person_voice(&rig.shell, &fakes.voices, request(number), person, voice)
    };
    let unknown = choose(1, 0, Some("made-up"));
    assert_eq!(unknown, Err(code(ErrorCode::VoiceUnknown)));
    assert_eq!(
        choose(1, MAX_PEOPLE, Some(KNOWN)),
        Err(ShellError::InvalidArgument)
    );
    choose(3, 1, Some(OTHER)).unwrap();
    // Asked for before, arrived after.
    choose(2, 1, None).unwrap();
    choose(1, 3, Some(KNOWN)).unwrap();
    settings::set_voice_per_person(&rig.shell, true).unwrap();
    let saved = || rig.shell.engine().snapshot().settings;
    assert!(wait_for(WAIT, || saved().voice_per_person));
    let named = |name| Some(VoiceChoice::Prebuilt(VoiceName::new(name).unwrap()));
    assert_eq!(
        saved().people_voices,
        [None, named(OTHER), None, named(KNOWN)]
    );
}

#[test]
fn the_reproduced_voice_needs_no_list() {
    let rig = Rig::start(Key::Missing);
    let fakes = Fakes::new();
    commands::set_voice(
        &rig.shell,
        &fakes.voices,
        fakes.next(),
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
fn a_preview_does_not_wait_for_the_request_of_the_one_before() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    fakes.speaker.holding.store(true, Ordering::SeqCst);
    thread::scope(|scope| {
        let first = scope.spawn(|| fakes.play(&rig.shell, DirectionDto::Outbound, KNOWN));
        assert!(wait_for(WAIT, || fakes.speaker.said().len() == 1));
        let second = fakes.play(&rig.shell, DirectionDto::Outbound, OTHER);
        assert_eq!(second, Ok(()));
        assert_eq!(fakes.output.devices().len(), 1);
        assert!(!first.is_finished());
        fakes.speaker.holding.store(false, Ordering::SeqCst);
        assert_eq!(first.join().unwrap(), Ok(()));
    });
    // The first one, no longer wanted, was never heard.
    assert_eq!(fakes.output.devices().len(), 1);
}

#[test]
fn the_start_of_the_sound_is_told_once_and_only_if_heard() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    let started = AtomicUsize::new(0);
    let on_start = || {
        assert_eq!(fakes.speaker.said().len(), 1);
        started.fetch_add(1, Ordering::SeqCst);
    };
    let play = |number| {
        let outbound = DirectionDto::Outbound;
        fakes.play_asked(&rig.shell, request(number), outbound, KNOWN, &on_start)
    };
    play(2).unwrap();
    assert_eq!(started.load(Ordering::SeqCst), 1);
    // Asked before, arrived after.
    play(1).unwrap();
    assert_eq!(started.load(Ordering::SeqCst), 1);
}

#[test]
fn a_late_stop_spares_the_preview_asked_after_it() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    let ticket = fakes.voices.begin_preview(request(2));
    fakes.voices.stop_preview_asked(request(1));
    commands::play_voice_preview(
        &rig.shell,
        &fakes.voices,
        ticket,
        DirectionDto::Outbound,
        KNOWN.to_owned(),
        &|| (),
    )
    .unwrap();
    assert_eq!(fakes.output.devices().len(), 1);
    // And a preview arrived after its own stop is not played.
    fakes.voices.stop_preview_asked(request(4));
    let late = fakes.play_asked(
        &rig.shell,
        request(3),
        DirectionDto::Outbound,
        OTHER,
        &|| (),
    );
    assert_eq!(late, Ok(()));
    assert_eq!(fakes.output.devices().len(), 1);
}

#[test]
fn a_turn_already_over_asks_for_nothing() {
    let rig = Rig::start(Key::Stored);
    add_headphones(&rig);
    let fakes = Fakes::new();
    let ticket = fakes.voices.begin_preview(fakes.next());
    fakes.voices.stop_preview();
    let played = commands::play_voice_preview(
        &rig.shell,
        &fakes.voices,
        ticket,
        DirectionDto::Outbound,
        KNOWN.to_owned(),
        &|| (),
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
