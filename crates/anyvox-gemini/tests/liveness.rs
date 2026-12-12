//! A half-dead connection (server silent, no longer reading, socket left
//! open) never leaves the session hanging, while a session at rest is not
//! cut.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::translation::{SessionEvent, TranslationConnector};
use anyvox_core::session::close_reason::CloseReason;
use anyvox_fake_gemini::{Scenario, TimeScale};
use anyvox_gemini::ClientConfig;
use common::*;

/// Time before the fake stalls, after `setupComplete`.
const STALL_AFTER: Duration = Duration::from_millis(200);
/// Watchdog of these tests.
const RESPONSE_TIMEOUT: Duration = Duration::from_millis(600);

fn stalled() -> Harness {
    Harness::start(Scenario::stalled(STALL_AFTER), TimeScale::REAL_TIME)
}

fn open(harness: &Harness, secrets: Arc<dyn SecretStore>) -> Session {
    let connector = harness.connector(secrets).with_config(ClientConfig {
        response_timeout: RESPONSE_TIMEOUT,
        send_timeout: Duration::from_millis(500),
        ..fast_config()
    });
    Session::new(connector.open(&session_config()))
}

#[test]
fn unanswered_audio_closes_as_network() {
    let harness = stalled();
    let mut session = open(&harness, MemorySecrets::with_key(KEY));
    session.ready();
    std::thread::sleep(STALL_AFTER * 2);
    let sent = Instant::now();
    session.pair.tx.send_audio(&[3; 1_600]).unwrap();
    assert_eq!(
        session.until_closed().last(),
        Some(&SessionEvent::Closed(CloseReason::Network))
    );
    let waited = sent.elapsed();
    assert!(waited >= RESPONSE_TIMEOUT, "closed after {waited:?}");
    assert!(waited < RESPONSE_TIMEOUT * 5, "closed after {waited:?}");
}

#[test]
fn session_at_rest_is_not_cut() {
    let harness = stalled();
    let mut session = open(&harness, MemorySecrets::with_key(KEY));
    session.ready();
    session.assert_silent(RESPONSE_TIMEOUT * 3);
}

#[test]
fn close_is_bounded_when_the_server_no_longer_answers() {
    let harness = stalled();
    let mut session = open(&harness, MemorySecrets::with_key(KEY));
    session.ready();
    std::thread::sleep(STALL_AFTER * 2);
    let asked = Instant::now();
    session.pair.tx.close();
    assert_eq!(
        session.until_closed().last(),
        Some(&SessionEvent::Closed(CloseReason::Local))
    );
    assert!(asked.elapsed() < Duration::from_secs(3));
}

#[test]
fn dropping_the_receiver_closes_the_session() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    let common::Session { pair, .. } = session;
    drop(pair.rx);
    eventually(|| harness.fake.recorder().connections()[0].client_close == Some(1000));
    drop(pair.tx);
}
