//! Usage accounts kept by the engine: session, day and month, priced only
//! with a paid key, saved regularly, on stop and on close.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::settings::Settings;
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::metrics::usage::{TokenUsage, UsageTotals};
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::ports::usage_store::UsageRecord;
use anyvox_testkit::fake_calendar::FakeCalendar;
use anyvox_testkit::memory_secrets::MemorySecretStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::signals;
use engine_support::{Harness, settings_with_languages, test_date};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn speech(seconds: f64) -> Vec<f32> {
    signals::speech_like(RATE, Duration::from_secs_f64(seconds), 5)
}

fn silence(seconds: f64) -> Vec<f32> {
    signals::silence(RATE, Duration::from_secs_f64(seconds))
}

fn start(active_key: KeySlot, usage: &MemoryUsageStore) -> Harness {
    let saved = Settings {
        active_key,
        ..settings_with_languages()
    };
    let keys = MemorySecretStore::with_keys(Some("free"), Some("paid")).expect("valid keys");
    Harness::with_usage(saved, keys, usage.clone(), FakeCalendar::new(test_date()))
}

/// Translates and uses 100 input and 50 output tokens (200 micro-dollars).
fn use_some(h: &mut Harness) {
    use_up_to(h, 1);
}

/// Translates until the open session has used `times` as much in all: a
/// session reports its totals, and is kept when translation goes off.
fn use_up_to(h: &mut Harness, times: u64) {
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    h.service
        .last()
        .expect("open")
        .emit(SessionEvent::Usage(TokenUsage {
            input_tokens: 100 * times,
            output_tokens: 50 * times,
        }));
    h.run(&silence(1.2));
}

#[test]
fn a_paid_key_costs_and_a_free_one_does_not() {
    for (slot, cost) in [
        (KeySlot::Paid, UsdMicros(200)),
        (KeySlot::Free, UsdMicros::ZERO),
    ] {
        let mut h = start(slot, &MemoryUsageStore::new());
        use_some(&mut h);
        let usage = h.snapshot().usage;
        for totals in [usage.session, usage.today, usage.month] {
            assert_eq!(totals.cost, cost, "{slot:?}");
            assert_eq!(totals.tokens.input_tokens, 100);
            assert!(totals.sent_audio >= Duration::from_millis(400));
        }
        assert_eq!(usage.peak_input_per_minute, 100);
    }
}

#[test]
fn the_session_starts_afresh_when_switched_on_again() {
    let mut h = start(KeySlot::Paid, &MemoryUsageStore::new());
    use_some(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(h.snapshot().usage.session.tokens.input_tokens, 100);
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.snapshot().usage.session, UsageTotals::default());
    assert_eq!(h.snapshot().usage.today.cost, UsdMicros(200));
}

#[test]
fn the_day_then_the_month_start_afresh_while_the_engine_runs() {
    let mut h = start(KeySlot::Paid, &MemoryUsageStore::new());
    use_some(&mut h);
    h.calendar
        .set_today(LocalDate::new(2026, 11, 16).expect("valid"));
    h.run(&silence(1.2));
    let usage = h.snapshot().usage;
    assert_eq!(usage.today.cost, UsdMicros::ZERO);
    assert_eq!(usage.month.cost, UsdMicros(200));
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.events.clear();
    h.calendar
        .set_today(LocalDate::new(2026, 12, 1).expect("valid"));
    h.run(&silence(1.2));
    assert_eq!(h.snapshot().usage.month, UsageTotals::default());
    let told = h.events.iter().any(
        |event| matches!(event, EngineEvent::UsageChanged(usage) if usage.month == UsageTotals::default()),
    );
    assert!(told, "shown without waiting for new usage");
}

#[test]
fn usage_is_saved_on_stop_on_close_and_every_half_minute() {
    let usage = MemoryUsageStore::new();
    let mut h = start(KeySlot::Paid, &usage);
    use_some(&mut h);
    assert_eq!(usage.saves(), 0, "not at every change");
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(usage.saves(), 1);
    assert_eq!(usage.saved().expect("saved").month.cost, UsdMicros(200));

    use_up_to(&mut h, 2);
    assert_eq!(usage.saves(), 1);
    h.run(&silence(31.0));
    assert!(usage.saves() >= 2, "saved while translating");
    assert_eq!(usage.saved().expect("saved").month.cost, UsdMicros(400));

    h.run(&speech(0.5));
    h.command(EngineCommand::Shutdown);
    let saved = usage.saved().expect("saved on close");
    assert_eq!(saved.month, h.snapshot().usage.month);
    assert_eq!(saved.today, h.snapshot().usage.today);
}

#[test]
fn saved_usage_goes_on_and_failures_are_told_once() {
    let mut record = UsageRecord::starting(test_date());
    record.month.cost = UsdMicros(5_000);
    let h = start(KeySlot::Paid, &MemoryUsageStore::with(record));
    assert_eq!(h.snapshot().usage.month.cost, UsdMicros(5_000));

    let failing = MemoryUsageStore::with(record);
    failing.set_failure(Some(ErrorCode::SettingsUnavailable));
    let mut h = start(KeySlot::Paid, &failing);
    let errors = |h: &Harness| {
        h.events
            .iter()
            .filter(|event| matches!(event, EngineEvent::Error { .. }))
            .count()
    };
    assert_eq!(h.snapshot().usage.month.cost, UsdMicros::ZERO);
    assert_eq!(errors(&h), 1, "unreadable");
    use_some(&mut h);
    for on in [false, true, false] {
        h.command(EngineCommand::SetTranslationEnabled(on));
        h.run(&speech(0.5));
    }
    assert_eq!(errors(&h), 2, "a failing save is told once");
}
