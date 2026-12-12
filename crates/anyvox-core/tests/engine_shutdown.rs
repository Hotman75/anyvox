//! J1-15: counters and usage held back by their once-a-second limit are
//! published when the engine shuts down, so the last snapshot is exact.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::signals;
use engine_support::Harness;

const RATE: u32 = INTERNAL_SAMPLE_RATE;
/// Audio carried by one chunk sent to the service.
const CHUNK: Duration = Duration::from_millis(100);

/// Steady voice: speech without pauses, so nothing but the counters changes.
fn voice(duration: Duration) -> Vec<f32> {
    signals::sine(RATE, 220.0, 0.3, duration)
}

/// Refusals counted after the last publication show in the snapshot left
/// at shutdown.
#[test]
fn shutdown_publishes_the_pending_counters() {
    let mut h = Harness::new();
    h.service.set_send_capacity(Some(0));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::silence(RATE, Duration::from_millis(500)));
    h.run(&voice(Duration::from_secs(2)));
    // Right after a publication of the counters...
    let block = voice(Duration::from_millis(10));
    let mut published = h.snapshot().outbound.send_errors;
    for _ in 0..200 {
        h.step(&block);
        if h.snapshot().outbound.send_errors != published {
            break;
        }
    }
    assert_ne!(h.snapshot().outbound.send_errors, published, "published");
    published = h.snapshot().outbound.send_errors;
    // ...refusals go on without being published...
    for _ in 0..30 {
        h.step(&block);
    }
    assert_eq!(h.snapshot().outbound.send_errors, published, "rate limited");
    // ...until the engine shuts down.
    h.command(EngineCommand::Shutdown);
    assert!(
        h.snapshot().outbound.send_errors > published,
        "refusals since the last publication lost"
    );
}

/// Audio sent after the last usage event is counted in the usage left at
/// shutdown, and announced.
#[test]
fn shutdown_publishes_the_pending_usage() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::silence(RATE, Duration::from_millis(500)));
    h.run(&voice(Duration::from_secs(3)));
    let usage_events = |h: &Harness| {
        h.events
            .iter()
            .filter(|e| matches!(e, EngineEvent::UsageChanged(_)))
            .count()
    };
    // Right after a usage event, half a second more of voice.
    let block = voice(Duration::from_millis(10));
    let seen = usage_events(&h);
    for _ in 0..200 {
        h.step(&block);
        if usage_events(&h) != seen {
            break;
        }
    }
    assert_ne!(usage_events(&h), seen, "usage published");
    for _ in 0..50 {
        h.step(&block);
    }
    let before = usage_events(&h);
    h.command(EngineCommand::Shutdown);

    let chunks: usize = h
        .service
        .sessions()
        .iter()
        .map(|session| session.sent_chunks().len())
        .sum();
    let expected = CHUNK * u32::try_from(chunks).expect("few chunks");
    assert_eq!(h.snapshot().usage.session.sent_audio, expected);
    assert!(usage_events(&h) > before, "final usage announced");
}
