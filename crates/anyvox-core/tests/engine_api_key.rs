//! J1-15: storing or clearing the API key acts on the session at once.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::ports::secrets::ApiKey;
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
    EngineCommand::SetApiKey(ApiKey::new("another-key").expect("valid key"))
}

/// Translation on, speech, and the service rejects the key; the user is
/// silent again.
fn blocked_by_rejected_key() -> Harness {
    let mut h = Harness::new();
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::KeyRejected));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    h.run(&signals::silence(RATE, Duration::from_millis(500)));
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

    h.command(EngineCommand::ClearApiKey);
    assert!(session.closed_by_client(), "session closed");
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::KeyMissing)
    );
    assert!(!h.snapshot().api_key_present);
    h.run(&speech(0.5));
    assert_eq!(h.service.opened(), 1, "no session without a key");
}
