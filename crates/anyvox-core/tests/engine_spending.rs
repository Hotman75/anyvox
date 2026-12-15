//! Spending cap and alerts: reaching the month's cap stops translation and
//! keeps it stopped until the condition falls, whatever made it fall; each
//! threshold is told once per period.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::reply::Reply;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::settings::Settings;
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::budget::{SpendingAlert, SpendingPeriod};
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::state::{BlockCause, SessionState};
use anyvox_testkit::fake_calendar::FakeCalendar;
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::memory_secrets::MemorySecretStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::signals;
use engine_support::{Harness, settings_with_languages, test_date};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const CAP: UsdMicros = UsdMicros(1_000);

fn speech(seconds: f64) -> Vec<f32> {
    signals::speech_like(RATE, Duration::from_secs_f64(seconds), 5)
}

fn silence(seconds: f64) -> Vec<f32> {
    signals::silence(RATE, Duration::from_secs_f64(seconds))
}

fn paid_settings() -> Settings {
    Settings {
        active_key: KeySlot::Paid,
        monthly_cap: Some(CAP),
        ..settings_with_languages()
    }
}

/// Both keys stored, going on from what `usage` holds.
fn start(saved: Settings, usage: &MemoryUsageStore) -> Harness {
    let keys = MemorySecretStore::with_keys(Some("free"), Some("paid")).expect("valid keys");
    Harness::with_usage(saved, keys, usage.clone(), FakeCalendar::new(test_date()))
}

fn harness(saved: Settings) -> Harness {
    start(saved, &MemoryUsageStore::new())
}

/// The open session reports `input_tokens` used in all since it opened (a
/// micro-dollar each).
fn spend(h: &mut Harness, input_tokens: u64) {
    let session = h.service.last().expect("a session is open");
    session.emit(SessionEvent::Usage(TokenUsage {
        input_tokens,
        output_tokens: 0,
    }));
    h.run(&silence(1.2));
}

fn switch(h: &mut Harness, on: bool) {
    h.command(EngineCommand::SetTranslationEnabled(on));
}

fn translate(h: &mut Harness) {
    switch(h, true);
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
}

/// Engine whose cap has just been spent.
fn spent() -> Harness {
    let mut h = harness(paid_settings());
    translate(&mut h);
    spend(&mut h, CAP.0);
    assert!(!h.snapshot().translation_enabled, "stopped at the cap");
    h
}

/// Times the spent cap was reported.
fn reports(h: &Harness) -> usize {
    h.events
        .iter()
        .filter(|event| {
            matches!(
                event,
                EngineEvent::Error {
                    code: ErrorCode::BudgetReached,
                    ..
                }
            )
        })
        .count()
}

fn alerts(h: &Harness) -> Vec<SpendingAlert> {
    h.events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::SpendingAlert(alert) => Some(*alert),
            _ => None,
        })
        .collect()
}

#[test]
fn reaching_the_cap_stops_translation_and_says_why_once() {
    let mut h = harness(paid_settings());
    translate(&mut h);
    spend(&mut h, CAP.0 - 1);
    assert!(h.snapshot().translation_enabled, "below the cap");
    spend(&mut h, CAP.0);
    assert!(!h.snapshot().translation_enabled);
    assert_eq!(reports(&h), 1);
    h.run(&speech(1.0));
    assert_eq!(reports(&h), 1, "not repeated");
}

#[test]
fn switching_on_is_refused_while_the_cap_is_spent() {
    let mut h = spent();
    let sessions = h.service.sessions().len();
    switch(&mut h, true);
    assert!(!h.snapshot().translation_enabled);
    assert_eq!(reports(&h), 2);
    h.run(&speech(1.0));
    assert_eq!(h.service.sessions().len(), sessions, "no session opened");
}

#[test]
fn every_way_out_of_the_cap_lets_translation_start_again() {
    type WayOut = fn(&mut Harness);
    let ways: [(&str, WayOut); 6] = [
        ("cap raised", |h| {
            h.command(EngineCommand::SetMonthlyCap(Some(UsdMicros(CAP.0 * 2))));
        }),
        ("cap removed", |h| {
            h.command(EngineCommand::SetMonthlyCap(None));
        }),
        ("cap of zero", |h| {
            h.command(EngineCommand::SetMonthlyCap(Some(UsdMicros::ZERO)));
        }),
        ("stop switched off", |h| {
            h.command(EngineCommand::SetStopAtCap(false));
        }),
        ("free key", |h| {
            let (reply, answer) = Reply::channel();
            h.command(EngineCommand::SelectApiKey {
                slot: KeySlot::Free,
                reply,
            });
            assert_eq!(answer.recv().expect("answered"), Ok(()));
        }),
        ("new month", |h| {
            h.calendar
                .set_today(LocalDate::new(2026, 12, 1).expect("valid"));
            h.run(&silence(1.2));
        }),
    ];
    for (name, way_out) in ways {
        let mut h = spent();
        way_out(&mut h);
        switch(&mut h, true);
        h.run(&speech(0.5));
        let state = h.snapshot().outbound.state;
        assert_eq!(state, SessionState::Streaming, "{name}");
        assert_eq!(reports(&h), 1, "{name}");
    }
}

#[test]
fn nothing_stops_without_the_option_nor_with_the_free_key() {
    for saved in [
        Settings {
            stop_at_cap: false,
            ..paid_settings()
        },
        Settings {
            active_key: KeySlot::Free,
            ..paid_settings()
        },
    ] {
        let mut h = harness(saved);
        translate(&mut h);
        spend(&mut h, CAP.0 * 10);
        assert!(h.snapshot().translation_enabled);
        assert_eq!(reports(&h), 0);
    }
}

#[test]
fn a_block_of_another_cause_is_kept() {
    let mut h = harness(paid_settings());
    translate(&mut h);
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::KeyRejected));
    let session = h.service.last().expect("open");
    session.emit(SessionEvent::Usage(TokenUsage {
        input_tokens: CAP.0,
        output_tokens: 0,
    }));
    session.emit(SessionEvent::Closed(CloseReason::KeyRejected));
    h.run(&silence(1.5));
    assert!(!h.snapshot().translation_enabled, "stopped at the cap");
    // The budget's way out must not lift the rejected key's block.
    h.command(EngineCommand::SetMonthlyCap(None));
    switch(&mut h, true);
    h.run(&silence(0.2));
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::KeyRejected)
    );
}

#[test]
fn try_my_voice_stops_at_the_cap_and_starts_again_after() {
    let mut h = harness(paid_settings());
    h.add_headphones();
    h.run(&silence(0.1));
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
    spend(&mut h, CAP.0);
    let blocked = SessionState::Blocked(BlockCause::Budget);
    assert_eq!(h.snapshot().outbound.state, blocked);
    assert_eq!(reports(&h), 1);
    // Entered again, it stays blocked and says why.
    h.command(EngineCommand::SetMode(Mode::Call));
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, blocked);
    assert_eq!(reports(&h), 2);
    h.command(EngineCommand::SetMonthlyCap(None));
    h.run(&silence(1.0));
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
}

#[test]
fn each_threshold_is_told_once_even_after_a_restart() {
    let saved = Settings {
        daily_cap: Some(UsdMicros(500)),
        stop_at_cap: false,
        ..paid_settings()
    };
    let usage = MemoryUsageStore::new();
    let mut h = start(saved.clone(), &usage);
    translate(&mut h);
    spend(&mut h, 600);
    let day = SpendingAlert {
        period: SpendingPeriod::Day,
        spent: UsdMicros(600),
        cap: UsdMicros(500),
    };
    assert_eq!(alerts(&h), vec![day]);
    spend(&mut h, 1_000);
    let month = SpendingAlert {
        period: SpendingPeriod::Month,
        spent: UsdMicros(1_000),
        cap: CAP,
    };
    assert_eq!(alerts(&h), vec![day, month]);
    // Saved at once: a restart, even after a crash, does not repeat them.
    let mut again = start(saved, &usage);
    translate(&mut again);
    spend(&mut again, 10);
    assert_eq!(alerts(&again), Vec::new());
    // The next day has its own alert, the month's stays told.
    again
        .calendar
        .set_today(LocalDate::new(2026, 11, 16).expect("valid"));
    again.run(&silence(1.2));
    spend(&mut again, 700);
    let periods: Vec<_> = alerts(&again).iter().map(|alert| alert.period).collect();
    assert_eq!(periods, vec![SpendingPeriod::Day]);
}

#[test]
fn a_threshold_set_below_what_is_spent_is_told_at_once() {
    let mut h = harness(Settings {
        monthly_cap: None,
        ..paid_settings()
    });
    translate(&mut h);
    spend(&mut h, 600);
    assert_eq!(alerts(&h), Vec::new());
    h.command(EngineCommand::SetDailyCap(Some(UsdMicros(100))));
    assert_eq!(alerts(&h).len(), 1);
    // Moved above the spending, it may be reached and told again.
    h.command(EngineCommand::SetDailyCap(Some(UsdMicros(700))));
    spend(&mut h, 700);
    assert_eq!(alerts(&h).len(), 2);
}
