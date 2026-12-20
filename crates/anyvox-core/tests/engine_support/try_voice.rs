//! Helpers shared by the "try my voice" engine tests.

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::try_voice::TryVoicePhase;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::config::mode::Mode;

use super::{Echo, Harness};

pub fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// Fake service answering each chunk with a 0.5 tone 400 ms later, and
/// quiet chunks with zeros (as the service does).
pub fn echo() -> Echo {
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    echo.answer_silence = false;
    echo
}

/// Runs `signal` while serving `echo`; returns the "try my voice" phase
/// after each step.
pub fn run(h: &mut Harness, echo: &mut Echo, signal: &[f32]) -> Vec<TryVoicePhase> {
    signal
        .chunks(BLOCK_SAMPLES)
        .map(|block| {
            echo.serve(h);
            h.step(block);
            h.snapshot().sentence.phase
        })
        .collect()
}

/// Steps silence while serving `echo` until the phase is `wanted` (at most
/// `limit` steps); returns whether it was reached.
pub fn run_until(h: &mut Harness, echo: &mut Echo, wanted: TryVoicePhase, limit: usize) -> bool {
    for _ in 0..limit {
        if h.snapshot().sentence.phase == wanted {
            return true;
        }
        echo.serve(h);
        h.step(&[0.0; BLOCK_SAMPLES]);
    }
    h.snapshot().sentence.phase == wanted
}

/// Harness in the "try my voice" mode, with headphones.
pub fn trying() -> Harness {
    let mut h = Harness::new();
    h.add_headphones();
    h.step(&[0.0; BLOCK_SAMPLES]);
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    h
}

/// The user clicks Stop: the recording is finished.
pub fn finish(h: &mut Harness) {
    h.command(EngineCommand::FinishTryVoice);
}
