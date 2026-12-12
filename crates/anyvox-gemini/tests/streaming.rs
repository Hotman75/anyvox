//! Audio both ways, usage totals, local close.

mod common;

use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::translation::{SendError, SessionEvent};
use anyvox_core::session::close_reason::CloseReason;
use anyvox_fake_gemini::{Scenario, TimeScale, fixtures};
use common::*;

#[test]
fn audio_goes_through_and_usage_is_a_running_total() {
    let harness = Harness::start(Scenario::normal(), TimeScale::accelerated(20.0));
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    for _ in 0..20 {
        session.pair.tx.send_audio(&[700; 1_600]).unwrap();
    }
    session.pair.tx.end_audio_stream().unwrap();

    let full = TokenUsage {
        input_tokens: 50,
        output_tokens: 50,
    };
    let mut samples = 0;
    let mut usage = Vec::new();
    while samples < 48_000 || usage.last() != Some(&full) {
        match session.next() {
            SessionEvent::Audio(block) => {
                assert!(block.iter().all(|&s| s == 700));
                samples += block.len();
            }
            SessionEvent::Usage(total) => usage.push(total),
            other => panic!("unexpected {other:?}"),
        }
    }
    // Two reports of 25 tokens each. Totals still waiting in the queue are
    // merged into the newest, so the first one (25) may never be seen; any
    // seen is a running total.
    let half = TokenUsage {
        input_tokens: 25,
        output_tokens: 25,
    };
    assert!(
        usage == vec![half, full] || usage == vec![full],
        "{usage:?}"
    );
    eventually(|| harness.fake.recorder().connections()[0].stream_ends == 1);
    let record = &harness.fake.recorder().connections()[0];
    assert_eq!(record.audio_messages, 20);
    assert_eq!(record.audio_samples, 32_000);

    session.pair.tx.close();
    let events = session.until_closed();
    assert_eq!(
        events.last(),
        Some(&SessionEvent::Closed(CloseReason::Local))
    );
    assert_eq!(session.pair.tx.send_audio(&[1]), Err(SendError::Closed));
    eventually(|| harness.fake.recorder().connections()[0].client_close == Some(1000));
}

#[test]
fn zero_blocks_are_passed_on() {
    let harness = Harness::start(
        Scenario::zeros_after_stream_end(),
        TimeScale::accelerated(10.0),
    );
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    session.pair.tx.send_audio(&[5; 4_000]).unwrap();
    session.pair.tx.end_audio_stream().unwrap();
    let mut zeros = 0;
    while zeros < 5 {
        if let SessionEvent::Audio(block) = session.next()
            && block.iter().all(|&s| s == 0)
        {
            zeros += 1;
        }
    }
}

#[test]
fn dropping_the_sender_closes_the_session() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    let common::Session { pair, .. } = &mut session;
    let tx = std::mem::replace(&mut pair.tx, Box::new(NullTx));
    drop(tx);
    assert_eq!(
        session.until_closed().last(),
        Some(&SessionEvent::Closed(CloseReason::Local))
    );
}

#[test]
fn recorded_session_replays_with_binary_frames() {
    let recording = fixtures::load(fixtures::NORMAL_WAV);
    let harness = Harness::start(Scenario::replay(recording), TimeScale::accelerated(50.0));
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    let events = session.until_closed();
    let blocks = events
        .iter()
        .filter(|e| matches!(e, SessionEvent::Audio(block) if block.len() == 6_000))
        .count();
    assert_eq!(blocks, 303);
    let last_usage = events.iter().rev().find_map(|e| match e {
        SessionEvent::Usage(total) => Some(*total),
        _ => None,
    });
    assert_eq!(
        last_usage,
        Some(TokenUsage {
            input_tokens: 71 * 25,
            output_tokens: 71 * 25
        })
    );
    // An unrequested normal closure is treated as a network loss.
    assert_eq!(
        events.last(),
        Some(&SessionEvent::Closed(CloseReason::Network))
    );
}

/// Stand-in sender, so the real one can be dropped.
struct NullTx;

impl anyvox_core::ports::translation::SessionTx for NullTx {
    fn send_audio(&mut self, _: &[i16]) -> Result<(), SendError> {
        Err(SendError::Closed)
    }
    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        Err(SendError::Closed)
    }
    fn close(&mut self) {}
}
