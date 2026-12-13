//! Opening a session: key handling, setup, refusals.

mod common;

use std::time::Duration;

use anyvox_core::ports::translation::{SendError, SessionEvent};
use anyvox_core::session::close_reason::CloseReason;
use anyvox_fake_gemini::{LIVE_PATH, Scenario, TimeScale};
use common::*;

#[test]
fn sends_the_key_in_the_header_and_a_single_setup() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    let record = &harness.fake.recorder().connections()[0];
    assert_eq!(record.path, LIVE_PATH);
    assert!(record.key_present && record.key_accepted);
    assert!(!record.key_in_url);
    assert_eq!(record.setups.len(), 1);
    let setup = &record.setups[0];
    assert_eq!(setup["model"], "models/gemini-4-live-translate");
    assert_eq!(
        setup["generationConfig"]["translationConfig"]["targetLanguageCode"],
        "fr"
    );
}

#[test]
fn audio_before_ready_is_refused() {
    let harness = Harness::start(
        Scenario::latency(Duration::from_millis(300)),
        TimeScale::REAL_TIME,
    );
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    assert_eq!(
        session.pair.tx.send_audio(&[1; 160]),
        Err(SendError::NotReady)
    );
    session.ready();
    assert_eq!(session.pair.tx.send_audio(&[1; 160]), Ok(()));
}

#[test]
fn missing_key_closes_without_connecting() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::empty());
    assert_eq!(
        session.next(),
        SessionEvent::Closed(CloseReason::KeyMissing)
    );
    let mut broken = harness.open(MemorySecrets::broken());
    assert_eq!(broken.next(), SessionEvent::Closed(CloseReason::KeyMissing));
    assert!(harness.fake.recorder().connections().is_empty());
}

#[test]
fn wrong_key_is_rejected() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::with_key("not-the-key"));
    assert_eq!(
        session.next(),
        SessionEvent::Closed(CloseReason::KeyRejected)
    );
}

#[test]
fn invalid_key_scenario_is_rejected() {
    let harness = Harness::start(Scenario::invalid_key(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    assert_eq!(
        session.next(),
        SessionEvent::Closed(CloseReason::KeyRejected)
    );
}

#[test]
fn unanswered_setup_times_out_as_unavailable_service() {
    let harness = Harness::start(Scenario::no_response(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    assert_eq!(
        session.next(),
        SessionEvent::Closed(CloseReason::ServiceUnavailable)
    );
}

#[test]
fn unreachable_service_is_an_unavailable_service() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let addr = harness.fake.addr();
    drop(harness.fake);
    let mut session = Session::new(anyvox_core::ports::translation::TranslationConnector::open(
        &anyvox_gemini::GeminiConnector::new(
            harness.runtime.handle().clone(),
            MemorySecrets::with_key(KEY),
        )
        .with_endpoint(
            anyvox_gemini::Endpoint::new(
                format!("ws://{addr}{LIVE_PATH}"),
                format!("http://{addr}/v1beta/voices"),
            )
            .expect("loopback endpoint"),
        )
        .with_config(fast_config()),
        &session_config(),
    ));
    assert_eq!(
        session.next(),
        SessionEvent::Closed(CloseReason::ServiceUnavailable)
    );
}

#[test]
fn close_while_connecting_is_local() {
    let harness = Harness::start(
        Scenario::latency(Duration::from_secs(5)),
        TimeScale::REAL_TIME,
    );
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.pair.tx.close();
    assert_eq!(session.next(), SessionEvent::Closed(CloseReason::Local));
    assert_eq!(session.pair.tx.send_audio(&[1]), Err(SendError::Closed));
}
