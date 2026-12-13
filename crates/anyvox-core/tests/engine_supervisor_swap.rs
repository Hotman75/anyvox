//! Supervisors replaced (a new key, a mode change): the sessions of the old
//! ones take time to close, and they still count. The new sessions wait
//! for them, so never more than three sessions are open, even for an
//! instant.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::ports::secrets::ApiKey;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::SessionState;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// Steps of the closing handshake: closes asked for complete this long
/// after.
const CLOSE_STEPS: usize = 40;

#[test]
fn a_new_key_waits_for_the_old_sessions_to_close() {
    let mut h = Harness::two_way(Policy::default());
    h.service.set_slow_close(true);
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.3]);
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mine = signals::speech_like(RATE, Duration::from_secs(6), 17);
    let theirs = signals::speech_like(RATE, Duration::from_secs(6), 19);

    let mut max_open = 0;
    let mut opened_before = 0;
    let mut closes_due = None;
    for (step, (mic, call)) in mine
        .chunks(BLOCK_SAMPLES)
        .zip(theirs.chunks(BLOCK_SAMPLES))
        .enumerate()
    {
        if step == 200 {
            opened_before = h.service.opened();
            assert_eq!(opened_before, 2, "one session per direction");
            // Paused (both sessions kept warm), a new key, back on at once
            // while both people talk.
            h.command(EngineCommand::SetTranslationEnabled(false));
            h.command(EngineCommand::SetApiKey {
                slot: KeySlot::Free,
                key: ApiKey::new("another-key").expect("valid key"),
            });
            h.command(EngineCommand::SetTranslationEnabled(true));
            closes_due = Some(step + CLOSE_STEPS);
        }
        if closes_due.is_some_and(|due| step >= due) {
            h.service.finish_closes();
        }
        echo.serve(&h);
        h.step_two_way(mic, call);
        max_open = max_open.max(h.service.open_now());
    }

    assert!(max_open <= 3, "{max_open} sessions open at once");
    assert_eq!(
        h.service.opened(),
        opened_before + 2,
        "both directions on the new key"
    );
    for session in &h.service.sessions()[..opened_before] {
        assert!(session.closed_by_client(), "old sessions closed");
    }
    for session in &h.service.sessions()[opened_before..] {
        assert!(!session.sent_samples().is_empty(), "the new key is used");
    }
    let snapshot = h.snapshot();
    for state in [snapshot.outbound.state, snapshot.inbound.state] {
        assert!(
            matches!(state, SessionState::Streaming | SessionState::Idle),
            "{state:?}"
        );
    }
}
