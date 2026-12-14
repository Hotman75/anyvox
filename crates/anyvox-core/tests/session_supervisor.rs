//! J1-7 through the supervisor: lifecycle, blocking errors, back-off and
//! warm sessions, on the fake connector and fake time.

mod session_support;

use std::time::Duration;

use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::action::SendRoute;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::{BlockCause, SessionState};
use anyvox_core::session::supervisor::SupervisorOutput;
use anyvox_testkit::fake_session::OpenBehavior;
use session_support::{MINUTE, Sim, config, conversation};

fn errors(outputs: &[SupervisorOutput]) -> Vec<ErrorCode> {
    outputs
        .iter()
        .filter_map(|o| match o {
            SupervisorOutput::Error(code) => Some(*code),
            _ => None,
        })
        .collect()
}

fn states(outputs: &[SupervisorOutput]) -> Vec<SessionState> {
    outputs
        .iter()
        .filter_map(|o| match o {
            SupervisorOutput::StateChanged(state) => Some(*state),
            _ => None,
        })
        .collect()
}

#[test]
fn nothing_opens_until_someone_speaks() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(5 * MINUTE, &|_, _| false);
    assert_eq!(sim.handle.opened(), 0);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Dormant);
    assert_eq!(sim.dirs[0].sup.route(), SendRoute::Discard);
}

#[test]
fn speech_connects_streams_then_idles_and_closes() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    let script = |_: usize, now: u64| (1_000..6_000).contains(&now);
    // The last answer comes at 6.1 s: the stream ends once it has been
    // quiet for `tail_quiet` (2 s).
    sim.run_until(8_000, &script);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);
    sim.run_until(8_100, &script);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Idle);
    let session = sim.service.session(1);
    assert_eq!(session.audio_stream_ends().len(), 1);
    sim.run_until(98_000, &script);
    assert_eq!(sim.dirs[0].sup.open_sessions(), 1);
    sim.run_until(98_100, &script);
    assert!(session.closed_by_client());
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Dormant);

    sim.settle();
    let dir = &sim.dirs[0];
    dir.assert_complete();
    assert_eq!(
        states(&dir.outputs),
        [
            SessionState::Dormant,
            SessionState::Connecting,
            SessionState::Streaming,
            SessionState::Idle,
            SessionState::Dormant,
        ]
    );
    // First translation 300 ms handshake + 200 ms latency after speech.
    assert_eq!(dir.played[0].at, 1_000 + 100 + 300 + 200);
}

#[test]
fn rejected_key_blocks_without_reconnecting() {
    let mut sim = Sim::new(1);
    sim.handle
        .set_open_behavior(OpenBehavior::Fail(CloseReason::KeyRejected));
    sim.dirs[0].sup.enable();
    sim.run_until(10 * MINUTE, &|_, now| conversation(now, 8_000, 1_500));
    sim.settle();
    let dir = &sim.dirs[0];
    assert_eq!(sim.handle.opened(), 1);
    assert_eq!(
        dir.sup.state(),
        SessionState::Blocked(BlockCause::KeyRejected)
    );
    assert_eq!(errors(&dir.outputs), [ErrorCode::ApiKeyRejected]);
    assert_eq!(dir.sup.output(), OutputRoute::Original);
}

#[test]
fn budget_block_closes_and_unblock_resumes() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(5_000, &|_, _| true);
    sim.dirs[0].sup.block(BlockCause::Budget);
    assert!(sim.service.session(1).closed_by_client());
    sim.run_until(60_000, &|_, _| true);
    assert_eq!(sim.handle.opened(), 1);
    sim.dirs[0].sup.unblock();
    sim.run_until(65_000, &|_, _| true);
    assert_eq!(sim.handle.opened(), 2);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);
}

#[test]
fn network_failures_back_off_and_play_the_original_voice() {
    let mut sim = Sim::new(1);
    sim.handle
        .set_open_behavior(OpenBehavior::Fail(CloseReason::Network));
    sim.dirs[0].sup.enable();
    sim.run_until(20_000, &|_, _| true);
    let opens = &sim.service.opens;
    let waits: Vec<u64> = opens.windows(2).map(|w| w[1] - w[0]).collect();
    // Each failure is read on the next step, then the back-off runs.
    assert_eq!(waits, [600, 1_100, 2_100, 4_100, 8_100]);
    let dir = &sim.dirs[0];
    let routes: Vec<OutputRoute> = dir
        .outputs
        .iter()
        .filter_map(|o| match o {
            SupervisorOutput::OutputChanged(route) => Some(*route),
            _ => None,
        })
        .collect();
    assert_eq!(routes, [OutputRoute::Silence, OutputRoute::Original]);
    assert!(
        errors(&dir.outputs)
            .iter()
            .all(|e| *e == ErrorCode::Network)
    );

    // The service comes back: translation resumes.
    sim.handle.set_open_behavior(OpenBehavior::Pending);
    sim.run_until(60_000, &|_, _| true);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);
    assert_eq!(sim.dirs[0].sup.output(), OutputRoute::Translation);
}

#[test]
fn switching_off_keeps_the_session_warm_for_ninety_seconds() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(5_000, &|_, _| true);
    sim.dirs[0].sup.disable();
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Warm);
    assert_eq!(sim.dirs[0].sup.route(), SendRoute::Discard);
    sim.run_until(30_000, &|_, _| true);
    sim.dirs[0].sup.enable();
    sim.run_until(35_000, &|_, _| true);
    assert_eq!(sim.handle.opened(), 1, "warm session reused");
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);

    sim.dirs[0].sup.disable();
    sim.run_until(35_000 + 89_900, &|_, _| false);
    assert_eq!(sim.dirs[0].sup.open_sessions(), 1);
    sim.run_until(35_000 + 90_000, &|_, _| false);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Off);
    assert!(sim.service.session(1).closed_by_client());
}

#[test]
fn usage_is_reported_as_deltas() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(2_000, &|_, _| true);
    let session = sim.service.session(1);
    for (input, output) in [(100, 50), (250, 80), (250, 80)] {
        session.emit(SessionEvent::Usage(TokenUsage {
            input_tokens: input,
            output_tokens: output,
        }));
    }
    sim.run_until(2_100, &|_, _| true);
    let usage: Vec<TokenUsage> = sim.dirs[0]
        .outputs
        .iter()
        .filter_map(|o| match o {
            SupervisorOutput::Usage(u) => Some(*u),
            _ => None,
        })
        .collect();
    assert_eq!(
        usage,
        [
            TokenUsage {
                input_tokens: 100,
                output_tokens: 50
            },
            TokenUsage {
                input_tokens: 150,
                output_tokens: 30
            },
        ]
    );
}

#[test]
fn early_go_away_renews_at_once() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(10 * MINUTE, &|_, now| conversation(now, 8_000, 1_500));
    sim.service.session(1).emit(SessionEvent::GoAway {
        time_left: Duration::from_secs(50),
    });
    sim.run_until(11 * MINUTE, &|_, now| conversation(now, 8_000, 1_500));
    sim.settle();
    let dir = &sim.dirs[0];
    assert_eq!(dir.translating_sessions(), [1, 2]);
    assert!(sim.service.session(1).closed_by_client());
    dir.assert_complete();
    // Switched during speech: B's translation, already heard, waits for
    // A's final quiet (`drain_successor_quiet`).
    // 1.5 s (a gap is better than a cut), plus one 100 ms tick.
    assert!(Policy::default().drain_successor_quiet <= Duration::from_millis(1_500));
    assert!(
        dir.longest_gap() <= 1_600,
        "gap of {} ms",
        dir.longest_gap()
    );
}

/// A language change while speaking: the replaced session, fed silence
/// while it finishes, has that silence counted for the usage; cut by the
/// service meanwhile, its end is not reported as a connection loss.
#[test]
fn a_draining_session_is_billed_and_its_cut_is_not_a_connection_loss() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(1_000, &|_, _| true);
    let SendRoute::Send(first) = sim.dirs[0].sup.route() else {
        panic!("streaming");
    };
    sim.dirs[0].sup.set_config(config("fr"));
    while sim.dirs[0].sup.route() == SendRoute::Send(first) {
        assert!(sim.now < 10_000, "switched");
        sim.step(&|_, _| true);
    }
    sim.run_until(sim.now + 200, &|_, _| true);
    assert!(sim.dirs[0].sup.take_drain_chunks_sent() > 0, "silence fed");
    let before = sim.dirs[0].outputs.len();
    assert!(
        sim.service
            .session(1)
            .emit(SessionEvent::Closed(CloseReason::Deadline)),
        "still draining"
    );
    sim.run_until(sim.now + 500, &|_, _| true);
    assert!(
        !sim.dirs[0].outputs[before..]
            .iter()
            .any(|o| matches!(o, SupervisorOutput::Closed(_))),
        "{:?}",
        &sim.dirs[0].outputs[before..]
    );
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);
}
