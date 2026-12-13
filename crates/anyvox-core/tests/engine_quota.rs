//! J2-5: a session refused for quota blocks the direction with a notice
//! given once; while the user keeps talking the engine tries again at most
//! once a minute, never in a loop, and not at all in silence.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::connection::{ConnectionQuality, UnavailableCause};
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::direction::Direction;
use anyvox_core::error::ErrorCode;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::{BlockCause, SessionState};
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const SILENCE: [f32; BLOCK_SAMPLES] = [0.0; BLOCK_SAMPLES];
const MINUTE: Duration = Duration::from_secs(60);

/// Steps `duration` of continuous speech (or silence), returning the time
/// of each session opened meanwhile.
fn run(h: &mut Harness, duration: Duration, speaking: bool) -> Vec<Duration> {
    let speech = signals::speech_like(RATE, Duration::from_secs(10), 2);
    let blocks: Vec<&[f32]> = speech.chunks(BLOCK_SAMPLES).collect();
    let steps = (duration.as_millis() / 10) as usize;
    let mut opens = Vec::new();
    for step in 0..steps {
        let before = h.service.opened();
        let block = if speaking {
            blocks[step % blocks.len()]
        } else {
            &SILENCE
        };
        h.step(block);
        if h.service.opened() > before {
            opens.push(h.now().since_origin());
        }
    }
    opens
}

fn quota_errors(h: &Harness) -> usize {
    h.events
        .iter()
        .filter(|e| {
            matches!(
                e,
                EngineEvent::Error {
                    code: ErrorCode::QuotaExceeded,
                    ..
                }
            )
        })
        .count()
}

#[test]
fn quota_blocks_and_retries_at_most_once_a_minute() {
    let mut h = Harness::new();
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::Quota));
    h.command(EngineCommand::SetTranslationEnabled(true));

    let opens = run(&mut h, 5 * MINUTE + Duration::from_secs(30), true);
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::Quota)
    );
    assert_eq!(
        h.snapshot().outbound.connection,
        ConnectionQuality::Unavailable(UnavailableCause::Quota)
    );
    assert!(opens.len() >= 2, "tried again while speaking: {opens:?}");
    assert!(opens.len() <= 6, "{} attempts in 5.5 minutes", opens.len());
    for pair in opens.windows(2) {
        assert!(pair[1] - pair[0] >= MINUTE, "attempts too close: {opens:?}");
    }
    assert_eq!(quota_errors(&h), 1, "the notice is given once");
    assert!(h.events.iter().any(|e| matches!(
        e,
        EngineEvent::ConnectionChanged {
            direction: Direction::Outbound,
            quality: ConnectionQuality::Unavailable(UnavailableCause::Quota),
        }
    )));
}

#[test]
fn no_attempt_in_silence_then_recovery_when_the_quota_is_back() {
    let mut h = Harness::new();
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::Quota));
    h.command(EngineCommand::SetTranslationEnabled(true));
    run(&mut h, Duration::from_secs(2), true);
    let refused = h.service.opened();
    assert_eq!(refused, 1);

    let opens = run(&mut h, 5 * MINUTE, false);
    assert!(opens.is_empty(), "no attempt in silence: {opens:?}");

    // The quota is back: the next attempt, made while talking, works.
    h.service.set_open_behavior(OpenBehavior::Ready);
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.3]);
    let speech = signals::speech_like(RATE, Duration::from_secs(70), 4);
    for block in speech.chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step(block);
    }
    assert_eq!(h.service.opened(), refused + 1, "one attempt, which worked");
    let outbound = &h.snapshot().outbound;
    assert!(
        !matches!(outbound.state, SessionState::Blocked(_)),
        "{:?}",
        outbound.state
    );
    assert_eq!(outbound.connection, ConnectionQuality::Normal);
    assert!(h.played().iter().any(|s| s.abs() > 0.1), "translated again");
    assert_eq!(quota_errors(&h), 1);
}

/// Steps `duration` with both people talking, returning the time of each
/// session opened meanwhile, whatever its direction.
fn run_two_way(h: &mut Harness, duration: Duration) -> Vec<Duration> {
    let speech = signals::speech_like(RATE, Duration::from_secs(10), 2);
    let blocks: Vec<&[f32]> = speech.chunks(BLOCK_SAMPLES).collect();
    let steps = (duration.as_millis() / 10) as usize;
    let mut opens = Vec::new();
    for step in 0..steps {
        let before = h.service.opened();
        h.step_two_way(
            blocks[step % blocks.len()],
            blocks[(step + 333) % blocks.len()],
        );
        if h.service.opened() > before {
            opens.push(h.now().since_origin());
        }
    }
    opens
}

/// The quota belongs to the key's project: both directions block at once
/// with one notice, try again once a minute between them, and both come
/// back when an attempt works.
#[test]
fn both_directions_share_the_quota() {
    let mut h = Harness::two_way(Policy::default());
    h.events.clear();
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::Quota));
    h.command(EngineCommand::SetTranslationEnabled(true));

    let opens = run_two_way(&mut h, 4 * MINUTE + Duration::from_secs(30));
    let snapshot = h.snapshot();
    for state in [snapshot.outbound.state, snapshot.inbound.state] {
        assert_eq!(state, SessionState::Blocked(BlockCause::Quota));
    }
    assert_eq!(quota_errors(&h), 1, "one notice for both directions");
    // Both may open before the first refusal; afterwards, one attempt a
    // minute for the whole key.
    let first_refused = opens
        .iter()
        .position(|at| *at > opens[0] + Duration::from_secs(1))
        .expect("tried again while talking");
    let retries = &opens[first_refused..];
    assert!(first_refused <= 2, "{opens:?}");
    assert!(retries[0] - opens[0] >= MINUTE, "{opens:?}");
    for pair in retries.windows(2) {
        assert!(pair[1] - pair[0] >= MINUTE, "attempts too close: {opens:?}");
    }
    assert!(retries.len() <= 4, "{opens:?}");

    // The quota is back: the next attempt works and lifts both blocks.
    h.service.set_open_behavior(OpenBehavior::Ready);
    run_two_way(&mut h, MINUTE + Duration::from_secs(5));
    let snapshot = h.snapshot();
    for state in [snapshot.outbound.state, snapshot.inbound.state] {
        assert!(!matches!(state, SessionState::Blocked(_)), "{state:?}");
    }
    assert_eq!(quota_errors(&h), 1);
}
