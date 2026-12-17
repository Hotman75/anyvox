//! Helpers shared by the tests of two voices told apart: a call where two
//! people speak, and the sessions translating each of them.

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::separation::SeparationState;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::FakeSessionControl;
use anyvox_testkit::fake_sink::Recording;
use anyvox_testkit::signals;

use super::{Echo, Harness};

/// Name of the second voice's own synthetic voice, which tells its sessions
/// from the first one's.
pub const SECOND_VOICE: &str = "second";

/// `secs` of speech.
pub fn speech(secs: u64, seed: u64) -> Vec<f32> {
    signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(secs), seed)
}

/// `secs` of silence.
pub fn silence(secs: u64) -> Vec<f32> {
    signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_secs(secs))
}

impl Harness {
    /// Two-way harness, the option on, translation still off.
    pub fn separated() -> Self {
        Self::separated_with(Policy::default(), Recording::All)
    }

    /// Like [`Harness::separated`] with another policy, the sinks keeping
    /// only `recording`.
    pub fn separated_with(policy: Policy, recording: Recording) -> Self {
        let mut h = Self::two_way_recording(policy, recording);
        h.command(EngineCommand::SetSecondVoice(second_voice()));
        h.command(EngineCommand::SetSeparateVoices(true));
        h
    }

    /// State of the separation, as published.
    pub fn separation_state(&self) -> SeparationState {
        self.snapshot().separation.state
    }

    /// Two people speak in the call: `first` and `second`, told apart.
    pub fn run_voices(&mut self, echo: &mut Echo, first: &[f32], second: &[f32]) {
        self.run_call(echo, &vec![0.0; first.len()], first, second);
    }

    /// Like [`Harness::run_voices`] while the user says `mic`.
    pub fn run_call(&mut self, echo: &mut Echo, mic: &[f32], first: &[f32], second: &[f32]) {
        let blocks = first
            .chunks(BLOCK_SAMPLES)
            .zip(second.chunks(BLOCK_SAMPLES))
            .zip(mic.chunks(BLOCK_SAMPLES));
        for ((one, other), mine) in blocks {
            echo.serve(self);
            let mix: Vec<f32> = one.iter().zip(other).map(|(a, b)| a + b).collect();
            self.separation.say(one, other);
            self.step_two_way(mine, &mix);
        }
    }

    /// Sessions translating the second voice, in opening order.
    pub fn second_sessions(&self) -> Vec<FakeSessionControl> {
        self.inbound_sessions()
            .into_iter()
            .filter(is_second)
            .collect()
    }

    /// Sessions translating the first voice, in opening order.
    pub fn first_sessions(&self) -> Vec<FakeSessionControl> {
        self.inbound_sessions()
            .into_iter()
            .filter(|session| !is_second(session))
            .collect()
    }
}

fn is_second(session: &FakeSessionControl) -> bool {
    session.config().voice == second_voice()
}

fn second_voice() -> VoiceChoice {
    VoiceChoice::Prebuilt(VoiceName::new(SECOND_VOICE).expect("valid name"))
}
