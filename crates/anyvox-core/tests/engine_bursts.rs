//! J1-15: a microphone handing its blocks over in bursts (the first ones
//! late) keeps the cable in real time: the blocks of silence standing in for
//! the late ones are not followed by the late blocks themselves, so nothing
//! is played twice as fast, the cable never overflows and the translation
//! is not pulled faster than it comes.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_testkit::signals;
use engine_support::{Echo, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
/// Blocks the microphone hands over at a time.
const BURST: usize = 5;

/// Position of `needle` in `haystack` from `from`, if any.
fn find(haystack: &[f32], needle: &[f32], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

/// Original voice: the cable gets one block per step, never more, refuses
/// nothing, and what it plays of the microphone is the microphone's own
/// blocks, in order, none twice.
#[test]
fn bursts_keep_the_original_voice_in_real_time() {
    let mut h = Harness::new();
    h.run(&signals::silence(RATE, Duration::from_secs(1)));
    let cable = h.cable().expect("cable open");
    let written = cable.written_count();
    let start = cable.written().len();
    let voice = signals::white_noise(RATE, 0.3, Duration::from_secs(2), 5);
    for block in voice.chunks(BLOCK_SAMPLES) {
        h.step_late(block, BURST);
    }
    let steps = (voice.len() / BLOCK_SAMPLES) as u64;
    let added = cable.written_count() - written;
    assert!(
        added <= (steps + 1) * BLOCK_SAMPLES as u64,
        "{} blocks written in {steps} steps",
        added / BLOCK_SAMPLES as u64
    );
    assert_eq!(cable.rejected_count(), 0, "cable overflowed");

    let out = &cable.written()[start..];
    let mut from = 0;
    let mut heard = 0;
    for block in voice.chunks(BLOCK_SAMPLES) {
        if let Some(at) = find(out, block, from) {
            from = at + BLOCK_SAMPLES;
            heard += 1;
        }
        assert!(
            find(out, block, from).is_none(),
            "a microphone block played twice"
        );
    }
    assert!(heard as u64 >= steps / BURST as u64, "{heard} blocks heard");
}

/// Translation: the bursts do not pull it faster than it comes, so it plays
/// without a hole while the user speaks, and the cable refuses nothing.
#[test]
fn bursts_play_the_translation_whole() {
    let mut h = Harness::new();
    let mut echo = Echo::new(Duration::from_millis(500), vec![0.3]);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_with(&signals::silence(RATE, Duration::from_secs(1)), |h| {
        echo.serve(h)
    });
    let cable = h.cable().expect("cable open");
    let start = cable.played().len();
    let speech = signals::speech_like(RATE, Duration::from_secs(4), 9);
    for block in speech.chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step_late(block, BURST);
    }
    assert_eq!(cable.rejected_count(), 0, "cable overflowed");
    // From 1.5 s into the speech (session open, answers flowing) to its end.
    let peaks = block_peaks(&cable.played()[start..]);
    let holes = peaks[150..400].iter().filter(|peak| **peak < 0.1).count();
    assert_eq!(holes, 0, "translation interrupted");
}
