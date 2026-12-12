//! J1-15: audio the session refuses shows in the snapshot.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::signals;
use engine_support::Harness;

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// A session that refuses every chunk: the refusals are counted and, once
/// the uplink's own queue is full, so are the chunks it had to drop.
#[test]
fn refused_and_dropped_chunks_are_published() {
    let mut h = Harness::new();
    h.service.set_send_capacity(Some(0));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::silence(RATE, Duration::from_millis(500)));
    assert_eq!(h.snapshot().outbound.send_errors, 0);
    assert_eq!(h.snapshot().outbound.dropped_outgoing, 0);

    h.run(&signals::speech_like(RATE, Duration::from_secs(8), 3));
    let snapshot = h.snapshot().outbound.clone();
    assert!(snapshot.send_errors > 0, "refusals not published");
    assert!(
        snapshot.dropped_outgoing > 0,
        "dropped chunks not published"
    );
}

/// A session that takes everything: nothing is reported.
#[test]
fn healthy_sending_reports_nothing() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::silence(RATE, Duration::from_millis(500)));
    h.run(&signals::speech_like(RATE, Duration::from_secs(3), 3));
    assert!(!h.service.sessions()[0].sent_samples().is_empty());
    assert_eq!(h.snapshot().outbound.send_errors, 0);
    assert_eq!(h.snapshot().outbound.dropped_outgoing, 0);
}

/// Refusals change the counters on every block while the session's queue
/// is full: the snapshot is still published about once a second, not every
/// 10 ms.
#[test]
fn refusals_do_not_publish_on_every_block() {
    let mut h = Harness::new();
    h.service.set_send_capacity(Some(0));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::silence(RATE, Duration::from_millis(500)));
    let speech = signals::speech_like(RATE, Duration::from_secs(5), 3);
    // Let the session open and the refusals start.
    let (start, rest) = speech.split_at(speech.len() / 5);
    h.run(start);
    h.engine.take_snapshot_changed();
    let before = h.snapshot().outbound.send_errors;
    let mut published = 0;
    h.run_with(rest, |h| {
        published += usize::from(h.engine.take_snapshot_changed());
    });
    let refused = h.snapshot().outbound.send_errors - before;
    // Refusals kept coming during these 4 s (hundreds of blocks)...
    assert!(refused >= 100, "{refused} refusals published meanwhile");
    // ...but the counters and the elapsed time went out once a second each,
    // at most.
    assert!(published <= 10, "snapshot published {published} times");
}
