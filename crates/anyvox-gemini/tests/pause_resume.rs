//! J3-1: after a pause with the session kept open, the first speech after
//! the resume reaches the (fake) service in under 100 ms, on the same
//! connection, and nothing is sent during the pause.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::notify::Notify;
use anyvox_core::session::action::SendRoute;
use anyvox_core::session::gate::RenewalGate;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::SessionState;
use anyvox_core::session::supervisor::Supervisor;
use anyvox_fake_gemini::{Scenario, TimeScale};
use common::*;

const RESUME_LIMIT: Duration = Duration::from_millis(100);
/// 20 ms of PCM16 at 16 kHz.
const CHUNK: [i16; 320] = [700; 320];

/// Short tails, so that the phrase before the pause ends quickly.
fn quick_policy() -> Policy {
    Policy {
        speech_tail: Duration::from_millis(100),
        tail_quiet: Duration::from_millis(100),
        first_audio_wait: Duration::from_millis(200),
        tail_max: Duration::from_secs(1),
        ..Policy::default()
    }
}

/// Polls `supervisor` until `done` holds, or fails after [`WAIT`].
fn poll_until(supervisor: &mut Supervisor, mut done: impl FnMut(&Supervisor) -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done(supervisor) {
        assert!(Instant::now() < deadline, "not reached in time");
        supervisor.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Polls `supervisor` for `duration`.
fn poll_for(supervisor: &mut Supervisor, duration: Duration) {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        supervisor.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn resuming_after_a_pause_sends_the_next_speech_within_100_ms() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let connector = Arc::new(harness.connector(MemorySecrets::with_key(KEY)));
    let mut supervisor = Supervisor::new(
        connector,
        Arc::new(MonotonicClock::new()),
        RenewalGate::new(),
        session_config(),
        quick_policy(),
        Notify::noop(),
    );
    let audio_messages = || harness.fake.recorder().connections()[0].audio_messages;

    // A first phrase, translated, then its stream over.
    supervisor.enable();
    supervisor.speech_started();
    poll_until(&mut supervisor, |s| matches!(s.route(), SendRoute::Send(_)));
    for _ in 0..10 {
        supervisor
            .sender()
            .expect("open")
            .send_audio(&CHUNK)
            .unwrap();
    }
    supervisor.held_audio_sent();
    supervisor.speech_ended();
    poll_until(&mut supervisor, |s| s.state() == SessionState::Idle);

    // The pause: speech is neither sent nor opens anything.
    supervisor.pause();
    assert!(supervisor.is_paused());
    poll_for(&mut supervisor, Duration::from_millis(200));
    let sent = audio_messages();
    supervisor.speech_started();
    assert_eq!(supervisor.route(), SendRoute::Discard);
    poll_for(&mut supervisor, Duration::from_millis(300));
    supervisor.speech_ended();
    assert_eq!(audio_messages(), sent, "nothing sent while paused");
    assert_eq!(supervisor.state(), SessionState::Idle, "session kept open");

    // The resume: the next speech goes out at once on the same session.
    let start = Instant::now();
    supervisor.resume();
    supervisor.speech_started();
    assert!(matches!(supervisor.route(), SendRoute::Send(_)));
    supervisor
        .sender()
        .expect("open")
        .send_audio(&CHUNK)
        .unwrap();
    while audio_messages() == sent {
        assert!(start.elapsed() < WAIT, "never sent");
        std::thread::sleep(Duration::from_millis(1));
    }
    let elapsed = start.elapsed();
    assert!(elapsed < RESUME_LIMIT, "resumed after {elapsed:?}");
    assert_eq!(
        harness.fake.recorder().connections().len(),
        1,
        "no new connection"
    );
}
