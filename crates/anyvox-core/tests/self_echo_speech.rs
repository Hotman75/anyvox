//! J2-4: the self-echo guard on speech-like audio (not tones), level by
//! level as the engine feeds it.
//!
//! - Two independent voices taking turns less than 2 s apart: the other
//!   person is almost never silenced.
//! - Our speech coming back 0.2 to 2 s later: once the delay is found, each
//!   return is removed.

use std::time::Duration;

use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::audio::level::Level;
use anyvox_core::echo::envelope::EchoEnvelope;
use anyvox_core::echo::features::BlockFeatures;
use anyvox_core::echo::self_echo::SelfEchoGuard;
use anyvox_testkit::signals;

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const FLOOR: f32 = 0.003;

fn samples(duration: Duration) -> usize {
    (duration.as_secs_f64() * f64::from(RATE)).round() as usize
}

/// Adds `signal` into `track` from `start`, scaled by `gain`.
fn mix(track: &mut Vec<f32>, start: usize, signal: &[f32], gain: f32) {
    if track.len() < start + signal.len() {
        track.resize(start + signal.len(), 0.0);
    }
    for (out, s) in track[start..].iter_mut().zip(signal) {
        *out += gain * s;
    }
}

fn levels(track: &[f32]) -> Vec<f32> {
    track
        .chunks(BLOCK_SAMPLES)
        .map(|block| Level::measure(block).rms)
        .collect()
}

/// Feeds the guard: `played` is what we played, `heard` what the call
/// brings; returns, per block, whether it was taken for echo.
fn screen(played: &[f32], heard: &[f32]) -> Vec<bool> {
    let features = |track: &[f32]| -> Vec<BlockFeatures> {
        track
            .chunks(BLOCK_SAMPLES)
            .map(BlockFeatures::measure)
            .collect()
    };
    let played = features(played);
    let heard = features(heard);
    let mut envelope = EchoEnvelope::new(FLOOR);
    let mut guard = SelfEchoGuard::new(FLOOR);
    (0..played.len().max(heard.len()))
        .map(|i| {
            envelope.push_features(played.get(i).copied().unwrap_or_default());
            guard.is_echo(heard.get(i).copied().unwrap_or_default(), &envelope)
        })
        .collect()
}

/// Share of the audible blocks of `voice` (aligned on the heard track)
/// taken for echo, counting only blocks where `echo` is inaudible.
fn silenced_share(taken: &[bool], voice: &[f32], echo: &[f32]) -> f64 {
    let voice = levels(voice);
    let echo = levels(echo);
    let mut audible = 0_usize;
    let mut silenced = 0_usize;
    for (i, level) in voice.iter().enumerate() {
        let echo_level = echo.get(i).copied().unwrap_or(0.0);
        if *level >= 0.01 && echo_level < FLOOR {
            audible += 1;
            if taken.get(i).copied().unwrap_or(false) {
                silenced += 1;
            }
        }
    }
    assert!(audible > 100, "{audible} audible blocks");
    silenced as f64 / audible as f64
}

/// Our turns and theirs, alternating, `gap` apart; returns (ours, theirs)
/// as two tracks of the same length.
fn turns(gap: Duration, seed: u64) -> (Vec<f32>, Vec<f32>) {
    let mut ours = Vec::new();
    let mut theirs = Vec::new();
    let mut at = 0;
    for turn in 0..6_u64 {
        let length = Duration::from_millis(2_000 + 500 * (turn % 3));
        // Odd seeds: the generator merges a seed with the next even one.
        let speech = signals::speech_like(RATE, length, seed * 1_000 + 2 * turn + 1);
        if turn % 2 == 0 {
            mix(&mut ours, at, &speech, 1.0);
        } else {
            mix(&mut theirs, at, &speech, 1.0);
        }
        at += speech.len() + samples(gap);
    }
    ours.resize(at, 0.0);
    theirs.resize(at, 0.0);
    (ours, theirs)
}

/// Two independent voices taking turns: the other person is never taken
/// for our echo, quiet or loud, with or without noise.
#[test]
fn independent_voices_taking_turns_go_through() {
    for gap_ms in [200, 1_500] {
        for seed in 1..=3 {
            let (ours, theirs) = turns(Duration::from_millis(gap_ms), seed);
            for gain in [0.3, 1.0] {
                let mut heard = Vec::new();
                mix(&mut heard, 0, &theirs, gain);
                let noise = signals::white_noise(
                    RATE,
                    0.25 * gain,
                    Duration::from_secs_f64(heard.len() as f64 / f64::from(RATE)),
                    seed,
                );
                for noisy in [false, true] {
                    let mut call = heard.clone();
                    if noisy {
                        mix(&mut call, 0, &noise, 1.0);
                    }
                    let taken = screen(&ours, &call);
                    let share = silenced_share(&taken, &theirs, &[]);
                    assert!(
                        share < 0.05,
                        "gap {gap_ms} ms, seed {seed}, gain {gain}, noise {noisy}: {:.1} % silenced",
                        share * 100.0
                    );
                }
            }
        }
    }
}

/// Our speech comes back through the call, 0.2 to 2 s later (not a whole
/// number of blocks), between turns of the other person: after the first
/// return, our echo is removed and the other person still goes through.
#[test]
fn our_speech_coming_back_is_removed_and_theirs_goes_through() {
    for delay_ms in [200.0, 512.5, 1_003.3, 1_497.9, 2_000.0] {
        let delay = samples(Duration::from_secs_f64(delay_ms / 1_000.0));
        let (ours, theirs) = turns(Duration::from_millis(2_300), 7);
        let mut echo = Vec::new();
        mix(&mut echo, delay, &ours, 0.4);
        echo.resize(ours.len(), 0.0);
        let mut call = echo.clone();
        mix(&mut call, 0, &theirs, 0.8);
        let taken = screen(&ours, &call);

        // Echo blocks after the first of our turns (plus its return).
        let echo_levels = levels(&echo);
        let first_turn_end = samples(Duration::from_millis(2_000)) / BLOCK_SAMPLES;
        let after = first_turn_end + delay / BLOCK_SAMPLES + 2;
        let theirs_levels = levels(&theirs);
        let (mut echo_blocks, mut removed) = (0, 0);
        for i in after..echo_levels.len() {
            let theirs_quiet = theirs_levels.get(i).copied().unwrap_or(0.0) < FLOOR;
            if echo_levels[i] >= 0.02 && theirs_quiet {
                echo_blocks += 1;
                if taken[i] {
                    removed += 1;
                }
            }
        }
        assert!(
            echo_blocks > 100,
            "{delay_ms} ms: {echo_blocks} echo blocks"
        );
        assert!(
            removed * 100 >= echo_blocks * 95,
            "{delay_ms} ms: {removed} of {echo_blocks} echo blocks removed"
        );
        let share = silenced_share(&taken, &theirs, &echo);
        assert!(
            share < 0.05,
            "{delay_ms} ms: {:.1} % of the other voice silenced",
            share * 100.0
        );
    }
}
