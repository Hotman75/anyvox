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

fn on_request() -> WholeSentence {
    WholeSentence::new(WholeSentenceConfig {
        end: SentenceEnd::OnRequest,
        ..WholeSentenceConfig::default()
    })
}

#[test]
fn on_request_pauses_never_play() {
    let mut sink = on_request();
    sink.speech_started(at(0));
    sink.push(&sound());
    sink.speech_ended(at(1_000));
    assert!(run(&mut sink, 1_000, 9_000).iter().all(|&p| p == 0.0));
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Listening);
    sink.finish(at(9_000));
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Translating);
    run(&mut sink, 9_000, 9_010);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Playing);
    run(&mut sink, 9_010, 9_200);
    assert_eq!(sink.outcome(), Some(TryVoiceOutcome::Played));
    // Over for good.
    sink.speech_started(at(9_200));
    sink.push(&sound());
    assert!(run(&mut sink, 9_200, 12_000).iter().all(|&p| p == 0.0));
}

#[test]
fn on_request_the_last_words_are_awaited() {
    let mut sink = on_request();
    sink.speech_started(at(0));
    sink.push(&sound());
    sink.speech_ended(at(1_000));
    run(&mut sink, 1_000, 4_000);
    sink.speech_started(at(4_000));
    run(&mut sink, 4_000, 5_000);
    sink.finish(at(5_000));
    sink.speech_ended(at(5_000));
    // Their translation is late: the first words do not play without it.
    assert!(run(&mut sink, 5_000, 8_000).iter().all(|&p| p == 0.0));
    sink.push(&sound());
    let peaks = run(&mut sink, 8_000, 10_000);
    let audible = peaks.iter().filter(|&&p| p > 0.01).count();
    assert!((19..=21).contains(&audible), "both: {audible}");
}

#[test]
fn on_request_untranslated_last_words_do_not_hold_the_rest_forever() {
    let mut sink = on_request();
    sink.speech_started(at(0));
    sink.push(&sound());
    sink.speech_ended(at(1_000));
    run(&mut sink, 1_000, 4_000);
    sink.speech_started(at(4_000));
    sink.speech_ended(at(4_500));
    sink.finish(at(4_500));
    run(&mut sink, 4_500, 8_490);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Translating);
    run(&mut sink, 8_490, 8_510);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Playing);
}

#[test]
fn on_request_the_limit_finishes_by_itself() {
    // Forgotten after a short sentence: nothing was cut.
    let mut sink = on_request();
    sink.speech_started(at(0));
    sink.push(&sound());
    sink.speech_ended(at(1_000));
    run(&mut sink, 0, 30_010);
    assert!(sink.is_finished());
    assert!(!sink.snapshot().too_long);
    assert_eq!(sink.snapshot().phase, TryVoicePhase::Playing);
}

#[test]
fn on_request_says_why_nothing_plays() {
    let mut silent = on_request();
    silent.finish(at(1_000));
    assert_eq!(silent.outcome(), Some(TryVoiceOutcome::NoSpeech));

    let mut unanswered = on_request();
    unanswered.speech_started(at(0));
    unanswered.speech_ended(at(1_000));
    // The wait counts from Stop, not from the end of speech.
    run(&mut unanswered, 1_000, 12_000);
    unanswered.finish(at(12_000));
    run(&mut unanswered, 12_000, 21_990);
    assert_eq!(unanswered.outcome(), None);
    run(&mut unanswered, 21_990, 22_010);
    assert_eq!(unanswered.outcome(), Some(TryVoiceOutcome::NoTranslation));
}

#[test]
fn on_request_a_late_first_translation_is_not_taken_for_the_last_words() {
    let mut sink = on_request();
    sink.speech_started(at(0));
    sink.speech_ended(at(1_000));
    run(&mut sink, 1_000, 2_000);
    sink.speech_started(at(2_000));
    run(&mut sink, 2_000, 2_500);
    // The first words' translation, while the last ones are being said.
    sink.push(&sound());
    run(&mut sink, 2_500, 4_000);
    sink.speech_ended(at(4_000));
    sink.finish(at(4_000));
    assert!(run(&mut sink, 4_000, 6_700).iter().all(|&p| p == 0.0));
    sink.push(&sound());
    let peaks = run(&mut sink, 6_700, 9_000);
    let audible = peaks.iter().filter(|&&p| p > 0.01).count();
    assert!((19..=21).contains(&audible), "both: {audible}");
}

#[test]
fn on_request_a_silent_recording_ends_at_the_limit() {
    let mut sink = on_request();
    run(&mut sink, 0, 29_990);
    assert_eq!(sink.outcome(), None);
    run(&mut sink, 29_990, 30_020);
    assert_eq!(sink.outcome(), Some(TryVoiceOutcome::NoSpeech));
}

#[test]
fn on_request_the_limit_within_a_short_pause_is_reported() {
    let mut sink = on_request();
    sink.speech_started(at(0));
    sink.push(&sound());
    run(&mut sink, 0, 29_500);
    sink.speech_ended(at(29_500));
    run(&mut sink, 29_500, 30_010);
    assert!(sink.is_finished());
    assert!(sink.snapshot().too_long);
}
