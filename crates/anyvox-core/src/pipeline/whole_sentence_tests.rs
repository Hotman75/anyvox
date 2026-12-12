//! Whole-sentence sink: nothing before the end of the sentence, the whole
//! sentence after, bounded length.

use super::*;
use crate::audio::format::BLOCK_SAMPLES;

/// 100 ms packet of a 24 kHz tone.
fn sound() -> Vec<i16> {
    (0..2_400)
        .map(|i| (8_000.0 * (i as f32 * 0.13).sin()) as i16)
        .collect()
}

fn at(ms: u64) -> Timestamp {
    Timestamp::from_origin(Duration::from_millis(ms))
}

/// Runs blocks from `from` (inclusive) to `to` (exclusive) in ms; returns
/// the peak of each block.
fn run(sink: &mut WholeSentence, from: u64, to: u64) -> Vec<f32> {
    let mut out = AudioBlock::silence();
    (from..to)
        .step_by(10)
        .map(|ms| {
            sink.next_block(at(ms), &mut out);
            out.samples().iter().fold(0.0_f32, |m, s| m.max(s.abs()))
        })
        .collect()
}

#[test]
fn starts_listening_and_ignores_audio_outside_a_sentence() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
    sink.push(&sound());
    assert!(run(&mut sink, 0, 3_000).iter().all(|&p| p == 0.0));
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
}

#[test]
fn plays_nothing_before_the_end_then_the_whole_sentence() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Translating);
    assert!(run(&mut sink, 0, 1_900).iter().all(|&p| p == 0.0));
    // 1 s of translation arriving while the user still speaks.
    for _ in 0..10 {
        sink.push(&sound());
    }
    assert!(run(&mut sink, 1_900, 2_000).iter().all(|&p| p == 0.0));
    sink.speech_ended(at(2_000));
    // Within the quiet delay after the last sound (at 1.9 s): nothing yet.
    assert!(run(&mut sink, 2_000, 3_400).iter().all(|&p| p == 0.0));
    let peaks = run(&mut sink, 3_400, 5_000);
    let playing: Vec<_> = peaks.iter().skip_while(|&&p| p == 0.0).collect();
    // 1 s of sound, played without a hole (the first block may be the
    // filter's onset, the last its tail).
    let audible = playing.iter().take_while(|&&&p| p > 0.01).count();
    assert!((99..=101).contains(&audible), "{audible} audible blocks");
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
}

#[test]
fn pauses_inside_the_sentence_are_kept_and_trailing_silence_dropped() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    sink.push(&vec![0; 2_400]); // leading silence, not stored
    sink.push(&sound());
    sink.push(&vec![0; 2_400]); // pause, kept
    sink.push(&sound());
    sink.push(&vec![0; 4_800]); // trailing silence, dropped
    sink.speech_ended(at(10));
    run(&mut sink, 10, 1_510);
    let peaks = run(&mut sink, 1_510, 2_500);
    let first = peaks.iter().position(|&p| p > 0.01).expect("plays");
    let last = peaks.iter().rposition(|&p| p > 0.01).expect("plays");
    assert!((29..=31).contains(&(last - first + 1)), "300 ms span");
    assert!(
        peaks[first + 12..first + 18].iter().all(|&p| p < 0.01),
        "pause"
    );
}

#[test]
fn gives_up_without_any_translation() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    sink.speech_ended(at(500));
    run(&mut sink, 0, 10_490);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Translating);
    run(&mut sink, 10_490, 10_520);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
}

#[test]
fn speech_past_the_limit_is_cut_with_a_fade() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    for _ in 0..50 {
        sink.push(&sound());
    }
    assert!(run(&mut sink, 0, 29_990).iter().all(|&p| p == 0.0));
    assert!(!sink.snapshot().too_long);
    let peaks = run(&mut sink, 29_990, 36_000);
    let snapshot = sink.snapshot();
    assert!(snapshot.too_long, "cut is reported");
    assert_eq!(snapshot.max_sentence_secs, 30);
    let first = peaks.iter().position(|&p| p > 0.01).expect("plays at once");
    assert!(first <= 2);
    let last = peaks.iter().rposition(|&p| p > 0.01).expect("plays");
    // The last block fades: quieter than the steady sound.
    assert!(peaks[last] < peaks[last - 5]);
    // Still reported after playback, until the next sentence.
    assert_eq!(snapshot.phase, TryVoicePhase::Listening);
    sink.speech_started(at(36_000));
    assert!(!sink.snapshot().too_long);
}

#[test]
fn a_translation_filling_the_memory_is_cut() {
    let config = WholeSentenceConfig {
        max_sentence: Duration::from_secs(1),
        ..WholeSentenceConfig::default()
    };
    let mut sink = WholeSentence::new(config);
    sink.speech_started(at(0));
    sink.speech_ended(at(200));
    for _ in 0..15 {
        sink.push(&sound());
    }
    run(&mut sink, 200, 210);
    let snapshot = sink.snapshot();
    assert!(snapshot.too_long);
    assert_eq!(snapshot.phase, TryVoicePhase::Playing);
    let peaks = run(&mut sink, 210, 3_000);
    let audible = peaks.iter().filter(|&&p| p > 0.01).count();
    assert!(audible <= 100, "at most the 1 s kept: {audible}");
}

#[test]
fn speech_during_playback_neither_interrupts_nor_starts_a_sentence() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    sink.push(&sound());
    sink.speech_ended(at(100));
    run(&mut sink, 100, 1_610);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Playing);
    sink.speech_started(at(1_610));
    sink.push(&sound());
    let peaks = run(&mut sink, 1_610, 2_000);
    assert!(
        peaks.iter().filter(|&&p| p > 0.01).count() <= 11,
        "100 ms only"
    );
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
}

#[test]
fn waits_for_quiet_after_the_end_of_speech_too() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    // Sound early in a long sentence...
    sink.push(&sound());
    run(&mut sink, 0, 5_000);
    // ...speech ends late: the early sound alone must not start playback.
    sink.speech_ended(at(5_000));
    assert!(run(&mut sink, 5_000, 6_000).iter().all(|&p| p == 0.0));
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Translating);
    // The rest of the translation arrives late and is played with it.
    for _ in 0..5 {
        sink.push(&sound());
    }
    assert!(run(&mut sink, 6_000, 7_500).iter().all(|&p| p == 0.0));
    let peaks = run(&mut sink, 7_500, 9_000);
    let audible = peaks.iter().filter(|&&p| p > 0.01).count();
    assert!((59..=61).contains(&audible), "600 ms played: {audible}");
}

#[test]
fn dropped_silence_does_not_fill_the_sentence() {
    let config = WholeSentenceConfig {
        max_sentence: Duration::from_secs(1),
        ..WholeSentenceConfig::default()
    };
    let mut sink = WholeSentence::new(config);
    sink.speech_started(at(0));
    sink.push(&sound());
    // 1.5 s of silence: the memory is full of it, nothing audible lost.
    sink.push(&vec![0; 36_000]);
    sink.speech_ended(at(100));
    run(&mut sink, 100, 1_700);
    assert!(!sink.snapshot().too_long);
}

#[test]
fn speech_past_the_limit_without_sound_is_not_reported_as_cut() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    run(&mut sink, 0, 30_100);
    let snapshot = sink.snapshot();
    assert!(!snapshot.too_long);
    assert_eq!(snapshot.phase, TryVoicePhase::Listening);
}

#[test]
fn fade_block_ends_playback_softly() {
    let mut sink = WholeSentence::new(WholeSentenceConfig::default());
    sink.speech_started(at(0));
    for _ in 0..10 {
        sink.push(&sound());
    }
    sink.speech_ended(at(100));
    run(&mut sink, 100, 1_700);
    assert!(sink.is_playing());
    let mut out = AudioBlock::silence();
    sink.fade_block(&mut out);
    let samples = out.samples();
    let head = samples[..48].iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let tail = samples[BLOCK_SAMPLES - 48..]
        .iter()
        .fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(tail < head / 5.0, "fades: {head} then {tail}");
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
}

#[test]
fn block_is_the_internal_size() {
    assert_eq!(SAMPLES_PER_BLOCK * 2, BLOCK_SAMPLES);
}
