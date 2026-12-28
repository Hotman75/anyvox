//! Global shortcuts: what is registered follows the settings, a refused
//! combination leaves the previous one, the pause shortcut never takes the
//! keys of the other, and a start asked outside the windows goes through
//! the engine, or comes back as a refusal.

mod support;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::shortcut::Shortcut;
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::usage_store::UsageRecord;
use anyvox_desktop::commands::{api_key, engine, settings, shortcut};
use anyvox_desktop::dto::api_keys::KeySlotDto;
use anyvox_desktop::error::ShellError;
use anyvox_desktop::start_refusals::{Refusal, StartRefusals};
use anyvox_desktop::toggle_shortcut::{
    KeyRegistrar, PauseShortcut, ToggleShortcut, TypedShortcut, keys,
};
use anyvox_testkit::memory_usage::MemoryUsageStore;
use support::{KEY, Key, Rig, wait_for};
use tauri_plugin_global_shortcut::Shortcut as Keys;

const WAIT: Duration = Duration::from_secs(5);
const DEFAULT: &str = "Ctrl+Alt+T";
const OTHER: &str = "Ctrl+Shift+F9";
const PAUSE: &str = "Ctrl+Alt+P";
const TYPED: &str = "Ctrl+Alt+K";

/// Windows' side: what is registered here, and what others hold.
#[derive(Clone, Debug, Default)]
struct FakeKeys(Arc<Mutex<Held>>);

#[derive(Debug, Default)]
struct Held {
    ours: Vec<Keys>,
    elsewhere: Vec<Keys>,
}

impl FakeKeys {
    fn with<T>(&self, read: impl FnOnce(&mut Held) -> T) -> T {
        read(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn take_elsewhere(&self, text: &str) {
        self.with(|held| held.elsewhere.push(combination(text)));
    }

    fn release_elsewhere(&self) {
        self.with(|held| held.elsewhere.clear());
    }

    fn registered(&self) -> Vec<Keys> {
        self.with(|held| held.ours.clone())
    }
}

impl KeyRegistrar for FakeKeys {
    fn register(&self, keys: Keys) -> Result<(), ShellError> {
        self.with(|held| {
            assert!(!held.ours.contains(&keys), "registered twice");
            if held.elsewhere.contains(&keys) {
                return Err(ShellError::ShortcutTaken);
            }
            held.ours.push(keys);
            Ok(())
        })
    }

    fn unregister(&self, keys: Keys) {
        self.with(|held| {
            assert!(held.ours.contains(&keys), "not registered");
            held.ours.retain(|own| *own != keys);
        });
    }
}

fn combination(text: &str) -> Keys {
    keys::parse(text).expect("valid combination")
}

fn saved(rig: &Rig) -> Option<String> {
    let settings = rig.shell.engine().snapshot().settings;
    settings.toggle_shortcut.map(|s| s.as_str().to_owned())
}

fn saves(rig: &Rig, expected: Option<&str>) -> bool {
    wait_for(WAIT, || saved(rig).as_deref() == expected)
}

fn saved_pause(rig: &Rig) -> Option<String> {
    let settings = rig.shell.engine().snapshot().settings;
    settings.pause_shortcut.map(|s| s.as_str().to_owned())
}

/// The service started on the default shortcut.
fn started(rig: &Rig, windows: &FakeKeys) -> ToggleShortcut {
    let service = ToggleShortcut::new(Box::new(windows.clone()));
    service.start(&rig.shell);
    service
}

#[test]
fn the_saved_shortcut_is_registered_at_start_and_replaced() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let service = started(&rig, &windows);
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
    assert_eq!(
        shortcut::toggle_shortcut_problem(&rig.shell, &service),
        None
    );

    shortcut::set_toggle_shortcut(&rig.shell, &service, Some(OTHER)).unwrap();
    assert_eq!(windows.registered(), [combination(OTHER)]);
    assert!(saves(&rig, Some(OTHER)));

    shortcut::set_toggle_shortcut(&rig.shell, &service, None).unwrap();
    assert!(windows.registered().is_empty());
    assert!(saves(&rig, None));
}

#[test]
fn a_refused_shortcut_leaves_the_previous_one() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let service = started(&rig, &windows);
    windows.take_elsewhere(OTHER);
    for (text, error) in [
        (OTHER, ShellError::ShortcutTaken),
        ("T", ShellError::ShortcutInvalid),
        ("Shift+T", ShellError::ShortcutInvalid),
        ("nonsense", ShellError::ShortcutInvalid),
        ("", ShellError::ShortcutInvalid),
    ] {
        let set = shortcut::set_toggle_shortcut(&rig.shell, &service, Some(text));
        assert_eq!(set, Err(error), "{text}");
        assert_eq!(windows.registered(), [combination(DEFAULT)], "{text}");
    }
    // Nothing was saved: a later change is the first one the engine sees.
    shortcut::set_toggle_shortcut(&rig.shell, &service, Some("F10")).unwrap();
    assert!(saves(&rig, Some("F10")));
}

#[test]
fn a_shortcut_taken_at_start_is_told_and_can_be_tried_again() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    windows.take_elsewhere(DEFAULT);
    let service = started(&rig, &windows);
    assert!(windows.registered().is_empty());
    assert_eq!(
        shortcut::toggle_shortcut_problem(&rig.shell, &service),
        Some(ShellError::ShortcutTaken)
    );

    windows.release_elsewhere();
    shortcut::set_toggle_shortcut(&rig.shell, &service, Some(DEFAULT)).unwrap();
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
    assert_eq!(
        shortcut::toggle_shortcut_problem(&rig.shell, &service),
        None
    );
}

#[test]
fn the_shortcut_is_released_while_a_new_one_is_pressed() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let service = started(&rig, &windows);

    shortcut::suspend_toggle_shortcut(&service, true, || true);
    assert!(windows.registered().is_empty());
    shortcut::suspend_toggle_shortcut(&service, false, || true);
    shortcut::suspend_toggle_shortcut(&service, false, || true);
    assert_eq!(windows.registered(), [combination(DEFAULT)]);

    // Refused while released: taking it back brings the previous one.
    windows.take_elsewhere(OTHER);
    shortcut::suspend_toggle_shortcut(&service, true, || true);
    let set = shortcut::set_toggle_shortcut(&rig.shell, &service, Some(OTHER));
    assert_eq!(set, Err(ShellError::ShortcutTaken));
    shortcut::suspend_toggle_shortcut(&service, false, || true);
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
}

#[test]
fn a_window_closed_before_the_release_gives_the_shortcut_back() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let service = started(&rig, &windows);
    // Closing came first, when there was nothing to take back.
    service.resume();
    shortcut::suspend_toggle_shortcut(&service, true, || {
        assert!(windows.registered().is_empty(), "looked at once released");
        false
    });
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
}

#[test]
fn nothing_stays_registered_for_a_stopped_engine() {
    let mut rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let service = started(&rig, &windows);
    rig.stop_engine();
    let set = shortcut::set_toggle_shortcut(&rig.shell, &service, Some(OTHER));
    assert_eq!(set, Err(ShellError::EngineStopped));
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
}

/// The pause service started next to the other one, on its default keys.
fn started_pause(rig: &Rig, windows: &FakeKeys) -> PauseShortcut {
    let service = PauseShortcut::new(Box::new(windows.clone()));
    service.start(&rig.shell);
    service
}

#[test]
fn the_pause_shortcut_is_its_own_and_never_the_other_one() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let toggle = started(&rig, &windows);
    let pause = started_pause(&rig, &windows);
    assert_eq!(saved_pause(&rig).as_deref(), Some(PAUSE));
    assert_eq!(
        windows.registered(),
        [combination(DEFAULT), combination(PAUSE)]
    );
    assert_eq!(shortcut::pause_shortcut_problem(&rig.shell, &pause), None);

    // The keys of the other shortcut are refused, both ways.
    let set = shortcut::set_pause_shortcut(&rig.shell, &pause, Some(DEFAULT));
    assert_eq!(set, Err(ShellError::ShortcutDuplicate));
    assert_eq!(
        windows.registered(),
        [combination(DEFAULT), combination(PAUSE)]
    );

    shortcut::set_pause_shortcut(&rig.shell, &pause, Some(OTHER)).unwrap();
    assert!(wait_for(WAIT, || saved_pause(&rig).as_deref() == Some(OTHER)));
    assert_eq!(saved(&rig).as_deref(), Some(DEFAULT));
    assert_eq!(
        windows.registered(),
        [combination(DEFAULT), combination(OTHER)]
    );
    let set = shortcut::set_toggle_shortcut(&rig.shell, &toggle, Some(OTHER));
    assert_eq!(set, Err(ShellError::ShortcutDuplicate));

    // Released and taken back with the other one.
    shortcut::suspend_toggle_shortcut(&pause, true, || true);
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
    shortcut::suspend_toggle_shortcut(&pause, false, || true);
    assert_eq!(
        windows.registered(),
        [combination(DEFAULT), combination(OTHER)]
    );

    shortcut::set_pause_shortcut(&rig.shell, &pause, None).unwrap();
    assert!(wait_for(WAIT, || saved_pause(&rig).is_none()));
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
}

fn started_typed(rig: &Rig, windows: &FakeKeys) -> TypedShortcut {
    let service = TypedShortcut::new(Box::new(windows.clone()));
    service.start(&rig.shell);
    service
}

#[test]
fn the_typed_shortcut_never_shares_the_keys_of_the_others() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    let toggle = started(&rig, &windows);
    let pause = started_pause(&rig, &windows);
    let typed = started_typed(&rig, &windows);
    assert!(windows.registered().contains(&combination(TYPED)));

    for taken in [DEFAULT, PAUSE] {
        let set = shortcut::set_typed_shortcut(&rig.shell, &typed, Some(taken));
        assert_eq!(set, Err(ShellError::ShortcutDuplicate), "{taken}");
    }
    let set = shortcut::set_toggle_shortcut(&rig.shell, &toggle, Some(TYPED));
    assert_eq!(set, Err(ShellError::ShortcutDuplicate));
    let set = shortcut::set_pause_shortcut(&rig.shell, &pause, Some(TYPED));
    assert_eq!(set, Err(ShellError::ShortcutDuplicate));

    shortcut::set_typed_shortcut(&rig.shell, &typed, None).unwrap();
    assert!(!windows.registered().contains(&combination(TYPED)));
    assert_eq!(shortcut::typed_shortcut_problem(&rig.shell, &typed), None);
}

#[test]
fn saved_twice_at_start_the_typed_shortcut_gives_way() {
    let rig = Rig::start(Key::Stored);
    let windows = FakeKeys::default();
    rig.shell
        .send(EngineCommand::SetToggleShortcut(Shortcut::new(TYPED)))
        .unwrap();
    assert!(wait_for(WAIT, || saved(&rig).as_deref() == Some(TYPED)));
    let toggle = started(&rig, &windows);
    let typed = started_typed(&rig, &windows);
    assert_eq!(windows.registered(), [combination(TYPED)]);
    assert_eq!(
        shortcut::typed_shortcut_problem(&rig.shell, &typed),
        Some(ShellError::ShortcutDuplicate)
    );
    // Its keys are free again: no need to restart the application.
    shortcut::set_toggle_shortcut(&rig.shell, &toggle, Some(OTHER)).unwrap();
    assert!(saves(&rig, Some(OTHER)));
    assert_eq!(shortcut::typed_shortcut_problem(&rig.shell, &typed), None);
    assert_eq!(
        windows.registered(),
        [combination(OTHER), combination(TYPED)]
    );
}

#[test]
fn saved_twice_at_start_the_keys_stay_with_the_switch() {
    let rig = Rig::start(Key::Stored);
    // Both saved with the same keys (an older or edited settings file).
    rig.shell
        .send(EngineCommand::SetPauseShortcut(Shortcut::new(DEFAULT)))
        .unwrap();
    assert!(wait_for(WAIT, || saved_pause(&rig).as_deref() == Some(DEFAULT)));
    let windows = FakeKeys::default();
    let pause = started_pause(&rig, &windows);
    let toggle = started(&rig, &windows);
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
    assert_eq!(shortcut::toggle_shortcut_problem(&rig.shell, &toggle), None);
    assert_eq!(
        shortcut::pause_shortcut_problem(&rig.shell, &pause),
        Some(ShellError::ShortcutDuplicate)
    );
    // Never taken by the pause, even after a suspension.
    shortcut::suspend_toggle_shortcut(&pause, true, || true);
    shortcut::suspend_toggle_shortcut(&pause, false, || true);
    assert_eq!(windows.registered(), [combination(DEFAULT)]);
}

#[test]
fn a_start_over_the_cap_comes_back_as_a_refusal() {
    let mut record = UsageRecord::starting(LocalDate::new(2026, 11, 15).unwrap());
    record.month.cost = UsdMicros(2_000_000);
    let rig = Rig::start_with_usage(Key::Stored, MemoryUsageStore::with(record));
    api_key::set_api_key(&rig.shell, KeySlotDto::Paid, KEY.to_owned()).unwrap();
    api_key::select_api_key(&rig.shell, KeySlotDto::Paid).unwrap();
    settings::set_monthly_cap(&rig.shell, Some(1_000_000)).unwrap();
    assert!(wait_for(WAIT, || {
        let cap = rig.shell.engine().snapshot().settings.monthly_cap;
        cap == Some(UsdMicros(1_000_000))
    }));

    let refusals = StartRefusals::default();
    let before = rig.sink.events().len();
    refusals.expect_answer(Instant::now());
    engine::toggle_translation(&rig.shell).unwrap();
    let expected = Refusal::Code(ErrorCode::BudgetReached.as_str());
    let mut read = before;
    assert!(wait_for(WAIT, || {
        let events = rig.sink.events();
        let fresh = &events[read..];
        read = events.len();
        fresh
            .iter()
            .any(|event| refusals.observe(event, Instant::now()) == Some(expected))
    }));
    assert!(!rig.shell.engine().snapshot().translation_enabled);
}
