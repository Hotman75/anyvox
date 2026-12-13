//! J2-4: echo between the two directions.
//!
//! - The other side's loudspeakers play what we sent and the call brings it
//!   back 0.2 to 2 s later: none of it reaches the inbound session.
//! - In speaker mode the microphone hears the call's translation: none of
//!   it reaches the outbound session.
//! - Real speech from the call still goes through while ours plays.

mod engine_support;

use std::collections::VecDeque;
use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::FakeSessionControl;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const SILENCE: [f32; BLOCK_SAMPLES] = [0.0; BLOCK_SAMPLES];
/// PCM16 level above which a sent sample is sound, not silence.
const AUDIBLE: u16 = 300;

/// Delay line: what goes in comes out `delay` later, scaled by `gain`.
struct Return {
    line: VecDeque<f32>,
    gain: f32,
}

impl Return {
    fn new(delay: Duration, gain: f32) -> Self {
        let samples = (delay.as_secs_f64() * f64::from(RATE)).round() as usize;
        Self {
            line: std::iter::repeat_n(0.0, samples).collect(),
            gain,
        }
    }

    /// Feeds `block` in and returns the block due out.
    fn pass(&mut self, block: &[f32]) -> Vec<f32> {
        self.line.extend(block.iter().map(|s| s * self.gain));
        self.line.drain(..BLOCK_SAMPLES).collect()
    }
}

fn loudest(sessions: &[FakeSessionControl]) -> u16 {
    sessions
        .iter()
        .flat_map(|s| s.sent_samples())
        .map(i16::unsigned_abs)
        .max()
        .unwrap_or(0)
}

/// Samples sent to `sessions` loud enough to be sound.
fn audible(sessions: &[FakeSessionControl]) -> usize {
    sessions
        .iter()
        .flat_map(|s| s.sent_samples())
        .filter(|s| s.unsigned_abs() >= AUDIBLE)
        .count()
}

/// Steps `mic`, the call bringing back what the cable played through
/// `back`; the translation answers with a speech-like voice.
fn talk_with_return(
    h: &mut Harness,
    echo: &mut Echo,
    back: &mut Return,
    call: &mut Vec<f32>,
    mic: &[f32],
) {
    for block in mic.chunks(BLOCK_SAMPLES) {
        echo.serve(h);
        h.step_two_way(block, call);
        let played = h.cable().map(|c| c.last_played(BLOCK_SAMPLES));
        *call = back.pass(&played.unwrap_or_else(|| SILENCE.to_vec()));
    }
}

/// Our own translation (a speech-like voice) coming back through the
/// call, 0.2 to 2 s later, louder or quieter. The first return may go
/// through while the echo path is found (at most `LEAK`); after that,
/// nothing audible of any return reaches the inbound session.
#[test]
fn our_translation_coming_back_is_never_sent_once_the_path_is_known() {
    /// Uplink samples (16 kHz) the first return may leak: the search
    /// window plus its confirmation, with a margin (1 s).
    const LEAK: usize = 16_000;
    for delay_ms in [200, 500, 1_000, 1_500, 2_000] {
        for gain in [0.3, 1.0] {
            let mut h = Harness::two_way(Policy::default());
            let mut echo = Echo::new(Duration::from_millis(400), vec![0.3]);
            echo.answer_silence = false;
            echo.speech = true;
            h.command(EngineCommand::SetTranslationEnabled(true));
            let mut back = Return::new(Duration::from_millis(delay_ms), gain);
            let mut call = SILENCE.to_vec();
            let pause = signals::silence(RATE, Duration::from_secs(4));
            let first = signals::speech_like(RATE, Duration::from_secs(4), 9);
            talk_with_return(
                &mut h,
                &mut echo,
                &mut back,
                &mut call,
                &signals::concat(&[&first, &pause]),
            );
            let leaked = audible(&h.inbound_sessions());
            let second = signals::speech_like(RATE, Duration::from_secs(4), 11);
            talk_with_return(
                &mut h,
                &mut echo,
                &mut back,
                &mut call,
                &signals::concat(&[&second, &pause]),
            );
            assert!(
                h.played().iter().any(|s| s.abs() > 0.1),
                "{delay_ms} ms: the cable played our translation"
            );
            assert!(
                leaked <= LEAK,
                "{delay_ms} ms, gain {gain}: {leaked} samples of the first return sent"
            );
            let after = audible(&h.inbound_sessions()) - leaked;
            assert_eq!(
                after, 0,
                "{delay_ms} ms, gain {gain}: {after} samples of the second return sent"
            );
        }
    }
}

/// The other person talking while our translation (a speech-like voice)
/// plays is not echo: nearly all of their speech reaches the inbound
/// session.
#[test]
fn the_other_person_still_goes_through_while_ours_plays() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.3]);
    echo.answer_silence = false;
    echo.speech = true;
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mine = signals::speech_like(RATE, Duration::from_secs(8), 4);
    let speech = signals::speech_like(RATE, Duration::from_secs(5), 8);
    let theirs = signals::concat(&[
        &signals::silence(RATE, Duration::from_secs(2)),
        &speech,
        &signals::silence(RATE, Duration::from_secs(1)),
    ]);
    for (mic, call) in mine.chunks(BLOCK_SAMPLES).zip(theirs.chunks(BLOCK_SAMPLES)) {
        echo.serve(&h);
        h.step_two_way(mic, call);
    }
    assert!(h.played().iter().any(|s| s.abs() > 0.1), "ours played");
    // Their audible samples, at the 16 kHz of the uplink.
    let threshold = f32::from(AUDIBLE) / 32_768.0;
    let expected = speech.iter().filter(|s| s.abs() >= threshold).count() / 3;
    let sent = audible(&h.inbound_sessions());
    assert!(
        sent * 10 >= expected * 9,
        "{sent} of about {expected} samples of their speech sent"
    );
}

/// Speaker mode: the microphone hears the call's translation from the
/// loudspeakers; nothing audible is sent to the outbound session.
#[test]
fn speaker_mode_keeps_the_call_translation_out_of_the_microphone() {
    let mut h = Harness::two_way(Policy::default());
    h.command(EngineCommand::SetSpeakerMode(true));
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.4]);
    echo.answer_silence = false;
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut room = Return::new(Duration::from_millis(20), 0.6);
    let mut mic = SILENCE.to_vec();
    let theirs = signals::speech_like(RATE, Duration::from_secs(4), 6);
    let after = signals::silence(RATE, Duration::from_secs(4));
    for call in signals::concat(&[&theirs, &after]).chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step_two_way(&mic, call);
        let played = h.headphones().map(|c| c.last_played(BLOCK_SAMPLES));
        mic = room.pass(&played.unwrap_or_else(|| SILENCE.to_vec()));
    }
    assert!(
        h.heard().iter().any(|s| s.abs() > 0.1),
        "the loudspeakers played the call's translation"
    );
    let loudest = loudest(&h.outbound_sessions());
    assert!(loudest < AUDIBLE, "{loudest} sent to the outbound session");
}
