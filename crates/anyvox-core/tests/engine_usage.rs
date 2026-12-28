//! Usage accounts kept by the engine: session, day and month, priced only
//! with a paid key, saved regularly, on stop and on close.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::saved_usage::SavedUsage;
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

/// Translates and uses 100 input and 50 output tokens (200 micro-dollars)
/// on the open session (a stop ends it: the next one counts from zero).
fn use_some(h: &mut Harness) {
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    h.service
        .last()
        .expect("open")
        .emit(SessionEvent::Usage(TokenUsage {
            input_tokens: 100,
            output_tokens: 50,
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
fn a_typed_text_is_accounted_for_while_translation_is_off() {
    let usage = MemoryUsageStore::new();
    let mut h = start(KeySlot::Paid, &usage);
    let tokens = TokenUsage {
        input_tokens: 100,
        output_tokens: 10,
    };
    h.command(EngineCommand::AddTextUsage { tokens, paid: true });
    h.run(&silence(0.1));
    let shown = h.snapshot().usage;
    assert_eq!(shown.today.cost, UsdMicros(60));
    assert_eq!(shown.month.tokens, tokens);
    assert_eq!(shown.peak_input_per_minute, 0);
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

    use_some(&mut h);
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

/// `cost` spent earlier in the month.
fn spent(cost: u64) -> UsageRecord {
    let mut record = UsageRecord::starting(test_date());
    record.month.cost = UsdMicros(cost);
    record
}

fn saved_usage_changes(h: &Harness) -> Vec<SavedUsage> {
    h.events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::SavedUsageChanged(state) => Some(*state),
            _ => None,
        })
        .collect()
}

fn errors(h: &Harness) -> Vec<ErrorCode> {
    h.events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::Error { code, .. } => Some(*code),
            _ => None,
        })
        .collect()
}

#[test]
fn saved_usage_goes_on_and_failing_saves_are_told_once() {
    let usage = MemoryUsageStore::with(spent(5_000));
    let mut h = start(KeySlot::Paid, &usage);
    assert_eq!(h.snapshot().usage.month.cost, UsdMicros(5_000));
    usage.set_failure(Some(ErrorCode::UsageUnavailable));
    use_some(&mut h);
    for on in [false, true, false] {
        h.command(EngineCommand::SetTranslationEnabled(on));
        h.run(&speech(0.5));
    }
    assert_eq!(errors(&h), [ErrorCode::UsageUnavailable]);
}

#[test]
fn unreadable_usage_is_never_replaced_and_is_added_to_once_read() {
    let usage = MemoryUsageStore::with(spent(5_000));
    usage.set_failure(Some(ErrorCode::UsageUnavailable));
    let mut h = start(KeySlot::Paid, &usage);
    use_some(&mut h);
    assert_eq!(h.snapshot().usage.month.cost, UsdMicros(200));
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.run(&silence(6.0));
    assert_eq!(errors(&h), [ErrorCode::UsageUnavailable], "told once");
    assert_eq!(usage.saved(), Some(spent(5_000)));

    usage.set_failure(None);
    h.run(&silence(6.0));
    assert_eq!(h.snapshot().usage.month.cost, UsdMicros(5_200));
    assert_eq!(h.snapshot().usage.today.cost, UsdMicros(200));
    h.command(EngineCommand::Shutdown);
    let saved = usage.saved().expect("saved");
    assert_eq!(saved.month.cost, UsdMicros(5_200), "added once");
}

#[test]
fn usage_readable_again_only_at_shutdown_is_added_to() {
    for (readable, expected) in [(true, 5_200), (false, 5_000)] {
        let usage = MemoryUsageStore::with(spent(5_000));
        usage.set_failure(Some(ErrorCode::UsageUnavailable));
        let mut h = start(KeySlot::Paid, &usage);
        use_some(&mut h);
        if readable {
            usage.set_failure(None);
        }
        h.command(EngineCommand::Shutdown);
        let saved = usage.saved().expect("kept");
        assert_eq!(saved.month.cost, UsdMicros(expected));
    }
}

#[test]
fn the_cap_applies_as_soon_as_the_usage_is_read() {
    let usage = MemoryUsageStore::with(spent(5_000));
    usage.set_failure(Some(ErrorCode::UsageUnavailable));
    let mut h = start(KeySlot::Paid, &usage);
    h.command(EngineCommand::SetMonthlyCap(Some(UsdMicros(5_000))));
    h.command(EngineCommand::SetStopAtCap(true));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&silence(1.0));
    assert!(h.snapshot().translation_enabled);
    usage.set_failure(None);
    h.run(&silence(5.5));
    assert!(!h.snapshot().translation_enabled);
    assert!(errors(&h).contains(&ErrorCode::BudgetReached));
}

#[test]
fn invalid_usage_starts_from_zero_and_is_saved_again() {
    let usage = MemoryUsageStore::new();
    usage.set_failure(Some(ErrorCode::UsageInvalid));
    let mut h = start(KeySlot::Paid, &usage);
    usage.set_failure(None);
    assert_eq!(errors(&h), [ErrorCode::UsageInvalid]);
    use_some(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(usage.saved().expect("saved").month.cost, UsdMicros(200));
}

#[test]
fn unread_usage_is_told_until_it_is_read() {
    let usage = MemoryUsageStore::with(spent(5_000));
    usage.set_failure(Some(ErrorCode::UsageUnavailable));
    let mut h = start(KeySlot::Paid, &usage);
    assert_eq!(h.snapshot().saved_usage, SavedUsage::Unread);
    h.command(EngineCommand::DismissUsageReset);
    h.run(&silence(6.0));
    assert_eq!(h.snapshot().saved_usage, SavedUsage::Unread);
    // Told, never a reason to refuse the start, even with a cap that stops.
    h.command(EngineCommand::SetMonthlyCap(Some(UsdMicros(9_000))));
    h.command(EngineCommand::SetStopAtCap(true));
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert!(h.snapshot().translation_enabled);

    usage.set_failure(None);
    h.run(&silence(6.0));
    assert_eq!(h.snapshot().saved_usage, SavedUsage::Read);
    assert_eq!(saved_usage_changes(&h), [SavedUsage::Read]);
}

#[test]
fn usage_found_invalid_later_is_a_reset() {
    let usage = MemoryUsageStore::new();
    usage.set_failure(Some(ErrorCode::UsageUnavailable));
    let mut h = start(KeySlot::Paid, &usage);
    usage.set_failure(Some(ErrorCode::UsageInvalid));
    h.run(&silence(6.0));
    assert_eq!(h.snapshot().saved_usage, SavedUsage::Reset);
    assert_eq!(saved_usage_changes(&h), [SavedUsage::Reset]);
}

#[test]
fn a_reset_is_told_until_dismissed_and_not_at_the_next_start() {
    let usage = MemoryUsageStore::new();
    for dismissed in [true, false] {
        usage.set_failure(Some(ErrorCode::UsageInvalid));
        let mut h = start(KeySlot::Paid, &usage);
        // The store put the file aside: the next reads work.
        usage.set_failure(None);
        h.run(&silence(6.0));
        assert_eq!(h.snapshot().saved_usage, SavedUsage::Reset);
        if dismissed {
            h.command(EngineCommand::DismissUsageReset);
            assert_eq!(h.snapshot().saved_usage, SavedUsage::Read);
        }
        h.command(EngineCommand::Shutdown);
        let next = start(KeySlot::Paid, &usage);
        assert_eq!(next.snapshot().saved_usage, SavedUsage::Read);
    }
}

#[test]
fn a_date_that_jumps_and_comes_back_keeps_the_month() {
    let mut h = start(KeySlot::Paid, &MemoryUsageStore::with(spent(5_000)));
    for (year, month, day) in [(2026, 11, 14), (2026, 10, 31), (2031, 1, 1)] {
        h.calendar
            .set_today(LocalDate::new(year, month, day).expect("valid"));
        h.run(&silence(1.2));
        h.calendar.set_today(test_date());
        h.run(&silence(1.2));
        assert_eq!(
            h.snapshot().usage.month.cost,
            UsdMicros(5_000),
            "back from {year}-{month}-{day}"
        );
    }
}
