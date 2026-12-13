//! Helpers shared by the "speak" mode engine tests.

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::mode::Mode;
use anyvox_core::config::speak::{SpeakOutput, SpeakPlayback};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;

use super::{Echo, Harness, settings_with_languages};

/// Fake service answering each chunk with a 0.5 tone 400 ms later, and
/// quiet chunks with zeros (as the service does).
pub fn echo() -> Echo {
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    echo.answer_silence = false;
    echo
}

/// Harness in the "speak" mode playing on the headphones with `playback`
/// and the echo guard `guard`; translation off.
pub fn speaking(playback: SpeakPlayback, guard: bool) -> Harness {
    let mut h = Harness::new();
    h.add_headphones();
    h.step(&[0.0; BLOCK_SAMPLES]);
    h.command(EngineCommand::SetMode(Mode::Speak));
    h.command(EngineCommand::SetSpeakPlayback(playback));
    h.command(EngineCommand::SetSpeakEchoGuard(guard));
    h
}

/// Harness in the "speak" mode to a file (no headphones), recording at
/// most `max`; translation off.
pub fn recording(max: Duration) -> Harness {
    let policy = Policy {
        recording_max: max,
        ..Policy::default()
    };
    let mut h = Harness::with_settings(policy, settings_with_languages());
    h.step(&[0.0; BLOCK_SAMPLES]);
    h.command(EngineCommand::SetMode(Mode::Speak));
    h.command(EngineCommand::SetSpeakOutput(SpeakOutput::File));
    h
}

/// `seconds` of a steady voice on the microphone.
pub fn voice(seconds: f32) -> Vec<f32> {
    signals::sine(
        INTERNAL_SAMPLE_RATE,
        300.0,
        0.3,
        Duration::from_secs_f32(seconds),
    )
}

/// `seconds` of silence on the microphone.
pub fn quiet(seconds: f32) -> Vec<f32> {
    signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_secs_f32(seconds))
}

/// Runs `signal` while serving `echo`.
pub fn talk(h: &mut Harness, echo: &mut Echo, signal: &[f32]) {
    for block in signal.chunks(BLOCK_SAMPLES) {
        echo.serve(h);
        h.step(block);
    }
}
