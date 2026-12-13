//! Server closures and handshake refusals, classified.

mod common;

use std::time::Duration;

use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_fake_gemini::{Scenario, TimeScale};
use common::*;

fn closed_with(scenario: Scenario, scale: TimeScale) -> CloseReason {
    let harness = Harness::start(scenario, scale);
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    match session.until_closed().pop() {
        Some(SessionEvent::Closed(reason)) => reason,
        other => panic!("expected a closure, got {other:?}"),
    }
}

#[test]
fn refused_configuration() {
    assert_eq!(
        closed_with(Scenario::config_refused(), TimeScale::REAL_TIME),
        CloseReason::Configuration
    );
}

#[test]
fn exhausted_quota() {
    assert_eq!(
        closed_with(Scenario::quota(), TimeScale::REAL_TIME),
        CloseReason::Quota
    );
}

#[test]
fn abrupt_drop_is_network() {
    assert_eq!(
        closed_with(
            Scenario::abrupt_drop(Duration::from_millis(200)),
            TimeScale::REAL_TIME
        ),
        CloseReason::Network
    );
}

#[test]
fn inactivity() {
    assert_eq!(
        closed_with(Scenario::idle_timeout(), TimeScale::accelerated(1_000.0)),
        CloseReason::Inactivity
    );
}

#[test]
fn handshake_refusals() {
    for (status, reason) in [
        (403, CloseReason::KeyRejected),
        (429, CloseReason::Quota),
        (503, CloseReason::ServiceUnavailable),
        (404, CloseReason::Protocol),
    ] {
        assert_eq!(
            closed_with(Scenario::handshake_rejected(status), TimeScale::REAL_TIME),
            reason,
            "status {status}"
        );
    }
}

#[test]
fn second_setup_recording_is_protocol() {
    let recording = anyvox_fake_gemini::fixtures::load(anyvox_fake_gemini::fixtures::SECOND_SETUP);
    assert_eq!(
        closed_with(Scenario::replay(recording), TimeScale::accelerated(20.0)),
        CloseReason::Protocol
    );
}

#[test]
fn invalid_key_recording_is_key_rejected() {
    let recording = anyvox_fake_gemini::fixtures::load(anyvox_fake_gemini::fixtures::INVALID_KEY);
    assert_eq!(
        closed_with(Scenario::replay(recording), TimeScale::REAL_TIME),
        CloseReason::KeyRejected
    );
}
