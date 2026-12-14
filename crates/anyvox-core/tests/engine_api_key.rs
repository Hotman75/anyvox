//! J1-15: storing or clearing the API key acts on the session at once.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::reply::Reply;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::state::{BlockCause, SessionState};
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::signals;
use engine_support::Harness;

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn speech(seconds: f64) -> Vec<f32> {
    signals::speech_like(RATE, Duration::from_secs_f64(seconds), 5)
}

fn new_key() -> EngineCommand {
    EngineCommand::SetApiKey {
        slot: KeySlot::Free,
        key: ApiKey::new("another-key").expect("valid key"),
    }
}

/// Translation on, speech, and the service rejects the key; the user is
/// silent again.
fn blocked_by_rejected_key() -> Harness {
    let mut h = Harness::new();
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::KeyRejected));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    h.run(&signals::silence(RATE, Duration::from_millis(1_000)));
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::KeyRejected)
    );
    h.service.set_open_behavior(OpenBehavior::Ready);
    h
}

/// A key stored while translation is off lifts the block: switching
/// translation back on does not fall back into it.
#[test]
fn key_stored_while_off_lifts_the_block() {
    let mut h = blocked_by_rejected_key();
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(h.snapshot().outbound.state, SessionState::Off);
    h.command(new_key());
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
}

/// A key stored while blocked shows in the snapshot right after the
/// command, without waiting for the next tick.
#[test]
fn key_stored_while_blocked_updates_the_snapshot_at_once() {
    let mut h = blocked_by_rejected_key();
    h.command(new_key());
    assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
    assert_eq!(h.snapshot().outbound.last_error, None);
}

/// Clearing the key closes the open session and blocks on the missing key.
#[test]
fn clearing_the_key_closes_the_session() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
    let session = h.service.last().expect("opened");

    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert!(session.closed_by_client(), "session closed");
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::KeyMissing)
    );
    assert!(!h.snapshot().api_key_present);
    h.run(&speech(0.5));
    assert_eq!(h.service.opened(), 1, "no session without a key");
}

/// A confirmed store answers once the credential store took the key.
#[test]
fn a_confirmed_store_answers_ok() {
    let mut h = blocked_by_rejected_key();
    let (reply, answer) = Reply::channel();
    h.command(EngineCommand::SetApiKeyConfirmed {
        slot: KeySlot::Free,
        key: ApiKey::new("another-key").expect("valid key"),
        reply,
    });
    assert_eq!(answer.recv(), Ok(Ok(())));
    assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
}

/// When the credential store refuses the key, the answer carries the code,
/// the previous key stays, and no error event doubles the answer.
#[test]
fn a_refused_confirmed_store_keeps_the_previous_key() {
    let mut h = Harness::new();
    h.secrets
        .set_failure(Some(ErrorCode::SecretStoreUnavailable));
    let (reply, answer) = Reply::channel();
    h.command(EngineCommand::SetApiKeyConfirmed {
        slot: KeySlot::Free,
        key: ApiKey::new("another-key").expect("valid key"),
        reply,
    });
    assert_eq!(answer.recv(), Ok(Err(ErrorCode::SecretStoreUnavailable)));
    assert!(h.snapshot().api_key_present);
    assert!(
        !h.events
            .iter()
            .any(|event| matches!(event, EngineEvent::Error { .. })),
        "no error event"
    );
    h.secrets.set_failure(None);
    let kept = h.secrets.load_api_key().expect("readable").expect("kept");
    assert_eq!(kept.expose(), "test-key");
}
