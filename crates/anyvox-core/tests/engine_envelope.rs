//! Sound traces handed out by the engine: only while levels are
//! subscribed, about 20 times a second, with what was heard, what was
//! really sent to the session and the translation played.

mod engine_support;

use std::collections::BTreeMap;
use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::envelope::EnvelopeBatch;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::direction::Direction;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// Outbound batches among the events.
fn batches(h: &Harness) -> Vec<&EnvelopeBatch> {
    h.events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::Envelope {
                direction: Direction::Outbound,
                batch,
            } => Some(batch),
            _ => None,
        })
        .collect()
}

/// Windows by number, the last batch sent for each winning.
fn windows(h: &Harness) -> BTreeMap<u64, (u8, u8, u8)> {
    let mut windows = BTreeMap::new();
    for batch in batches(h) {
        for i in 0..batch.captured.len() {
            windows.insert(
                batch.first_seq + i as u64,
                (batch.captured[i], batch.sent[i], batch.played[i]),
            );
        }
    }
    windows
}

#[test]
fn nothing_is_traced_without_subscription() {
    let mut h = Harness::new();
    h.run(&signals::sine(RATE, 300.0, 0.3, secs(1.0)));
    assert!(batches(&h).is_empty());
}

#[test]
fn heard_but_not_sent_while_translation_is_off() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetLevelsSubscribed(true));
    h.run(&signals::sine(RATE, 300.0, 0.3, secs(1.0)));
    let count = batches(&h).len();
    assert!((18..=22).contains(&count), "{count} batches in 1 s");
    let windows = windows(&h);
    let seqs: Vec<u64> = windows.keys().copied().collect();
    assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "{seqs:?}");
    assert!(windows.len() >= 45, "{} windows in 1 s", windows.len());
    assert!(windows.values().filter(|w| w.0 > 200).count() >= 45);
    assert!(windows.values().all(|w| w.1 == 0), "nothing sent");
    assert!(windows.values().all(|w| w.2 == 0), "no translation played");
}

#[test]
fn speech_sent_and_translation_played_are_traced() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetLevelsSubscribed(true));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(2.0), 3);
    let after = signals::silence(RATE, secs(3.0));
    let signal = signals::concat(&[&quiet, &speech, &after]);
    h.run_with(&signal, |h| echo.serve(h));

    let windows = windows(&h);
    let sent = windows.values().filter(|w| w.1 > 150).count();
    assert!(sent >= 40, "{sent} windows of speech sent");
    // What is sent is what was heard there: only the edge of a syllable,
    // carried a few samples on by the resampler, may fall in a silent window.
    let unheard: Vec<_> = windows
        .iter()
        .filter(|(_, w)| w.1 > 150 && w.0 == 0)
        .collect();
    assert!(unheard.len() <= 2, "{unheard:?}");
    let played = windows.values().filter(|w| w.2 > 200).count();
    assert!(played >= 50, "{played} windows of translation played");
    // The first second is silence: heard, not sent.
    let first = *windows.keys().next().expect("windows");
    assert!(
        windows.range(first..first + 40).all(|(_, w)| w.1 == 0),
        "silence before speech not sent"
    );
}

#[test]
fn unsubscribing_stops_the_traces() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetLevelsSubscribed(true));
    h.run(&signals::sine(RATE, 300.0, 0.3, secs(0.5)));
    h.command(EngineCommand::SetLevelsSubscribed(false));
    h.events.clear();
    h.run(&signals::sine(RATE, 300.0, 0.3, secs(0.5)));
    assert!(batches(&h).is_empty());
}
