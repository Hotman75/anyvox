use std::time::Duration;

use super::*;

fn at(ms: u64) -> Timestamp {
    Timestamp::from_origin(Duration::from_millis(ms))
}

fn holes(gaps: u64, gap_ms: u64) -> PlaybackStats {
    PlaybackStats {
        gaps,
        gap_ms,
        ..PlaybackStats::default()
    }
}

/// Captures `count` blocks of peak `peak` from `start_ms`, ordinals from
/// `first`.
fn capture(trace: &mut EnvelopeTrace, start_ms: u64, first: u64, count: u64, peak: f32) {
    for index in 0..count {
        trace.captured(at(start_ms + index * 10), first + index, peak);
    }
}

#[test]
fn nothing_changed_gives_no_batch() {
    let mut trace = EnvelopeTrace::new();
    assert_eq!(trace.take_batch(), None);
}

#[test]
fn two_blocks_make_one_window_of_their_peak() {
    let mut trace = EnvelopeTrace::new();
    trace.captured(at(1_000), 0, 0.1);
    trace.captured(at(1_010), 1, 1.0);
    trace.captured(at(1_020), 2, 0.0);
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.first_seq, 50);
    assert_eq!(batch.captured, [255, 0]);
    assert_eq!(batch.sent, [0, 0]);
    assert_eq!(batch.played, [0, 0]);
    assert_eq!(batch.gap, [false, false]);
    assert_eq!(trace.take_batch(), None);
}

#[test]
fn batches_carry_only_the_windows_changed() {
    let mut trace = EnvelopeTrace::new();
    capture(&mut trace, 0, 0, 10, 1.0);
    let first = trace.take_batch().expect("a batch");
    assert_eq!((first.first_seq, first.captured.len()), (0, 5));
    capture(&mut trace, 100, 10, 5, 1.0);
    let second = trace.take_batch().expect("a batch");
    assert_eq!(second.first_seq, 5);
    assert_eq!(second.captured.len(), 3);
    assert_eq!(second.gap.len(), 3);
}

#[test]
fn audio_not_sent_stays_unsent() {
    let mut trace = EnvelopeTrace::new();
    capture(&mut trace, 0, 0, 10, 1.0);
    let batch = trace.take_batch().expect("a batch");
    assert!(batch.captured.iter().all(|&b| b == 255));
    assert!(batch.sent.iter().all(|&b| b == 0));
}

#[test]
fn audio_sent_late_marks_the_window_it_was_captured_in() {
    let mut trace = EnvelopeTrace::new();
    capture(&mut trace, 0, 0, 20, 1.0);
    let _ = trace.take_batch();
    // The 4 first blocks go out later: windows 0 and 1 are sent again.
    for ordinal in 0..4 {
        trace.sent(ordinal, 1.0);
    }
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.first_seq, 0);
    assert_eq!(batch.sent, [255, 255], "only the windows sent again");
    assert_eq!(batch.captured, [255, 255]);
}

#[test]
fn a_block_too_old_is_not_sent() {
    let mut trace = EnvelopeTrace::new();
    capture(&mut trace, 0, 0, ORDINALS as u64 + 2, 0.5);
    let _ = trace.take_batch();
    trace.sent(0, 1.0);
    assert_eq!(trace.take_batch(), None);
}

#[test]
fn played_audio_goes_in_its_own_windows() {
    let mut trace = EnvelopeTrace::new();
    trace.played(at(2_000), 1.0);
    trace.played(at(2_010), 1.0);
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.first_seq, 100);
    assert_eq!(batch.played, [255]);
    assert_eq!(batch.captured, [0]);
}

#[test]
fn a_hole_marks_the_windows_before_playback_resumed() {
    let mut trace = EnvelopeTrace::new();
    trace.playback(holes(0, 0));
    for index in 0..10 {
        trace.played(at(1_000 + index * 10), 0.0);
        trace.playback(holes(0, 0));
    }
    // Playback resumes at 1 100 ms after a 60 ms hole.
    trace.played(at(1_100), 1.0);
    trace.playback(holes(1, 60));
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.first_seq, 50);
    // Windows 52 (1 040 ms) to 54 (1 080 ms) cover the hole; 55 plays.
    assert_eq!(batch.gap, [false, false, true, true, true, false]);
    assert_eq!(batch.played[5], 255);
}

#[test]
fn counts_going_back_are_a_new_reference() {
    let mut trace = EnvelopeTrace::new();
    trace.playback(holes(3, 300));
    trace.played(at(1_000), 1.0);
    trace.playback(holes(0, 0));
    trace.played(at(1_010), 1.0);
    trace.playback(holes(0, 0));
    let batch = trace.take_batch().expect("a batch");
    assert!(batch.gap.iter().all(|&gap| !gap));
}

#[test]
fn windows_too_old_are_dropped() {
    let mut trace = EnvelopeTrace::new();
    trace.captured(at(0), 0, 1.0);
    let _ = trace.take_batch();
    let later = WINDOWS as u64 * 20 + 1_000;
    trace.captured(at(later), 1, 1.0);
    trace.captured(at(0), 2, 1.0);
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.first_seq, later / 20);
    assert_eq!(batch.captured, [255]);
}

#[test]
fn a_batch_never_exceeds_the_windows_kept() {
    let mut trace = EnvelopeTrace::new();
    trace.captured(at(0), 0, 1.0);
    trace.captured(at(WINDOWS as u64 * 20 - 20), 1, 1.0);
    trace.captured(at(WINDOWS as u64 * 40), 2, 1.0);
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.captured.len(), WINDOWS);
    assert_eq!(batch.captured[WINDOWS - 1], 255);
}

/// Held audio sent late marks old windows: only those go out again, not
/// every newer window known.
#[test]
fn a_late_burst_sends_only_the_windows_it_changed() {
    let mut trace = EnvelopeTrace::new();
    // 1 s heard (windows 0 to 49), already handed out.
    capture(&mut trace, 0, 0, 100, 0.5);
    trace.take_batch().expect("a batch");
    // The first 100 ms go out now.
    for ordinal in 0..10 {
        trace.sent(ordinal, 0.5);
    }
    let batch = trace.take_batch().expect("a batch");
    assert_eq!(batch.first_seq, 0);
    assert_eq!(batch.sent.len(), 5);
}

/// Changes dropped while nobody listens do not come back in the next batch.
#[test]
fn cleared_changes_are_not_sent_later() {
    let mut trace = EnvelopeTrace::new();
    capture(&mut trace, 0, 0, 10, 1.0);
    trace.clear_changed();
    assert_eq!(trace.take_batch(), None);
    capture(&mut trace, 100, 10, 2, 1.0);
    let batch = trace.take_batch().expect("a batch");
    assert_eq!((batch.first_seq, batch.captured.len()), (5, 1));
}
