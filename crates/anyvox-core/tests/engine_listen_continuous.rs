//! The "listen" mode sends the application's sound continuously: a session
//! as soon as translation is on, no end of stream in the speaker's pauses
//! (the service translates only what it is sent), the stream ended only
//! after a long silence once the translation is quiet.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::Harness;
use engine_support::listen::{RATE, echo, play};

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

#[test]
fn a_session_opens_as_soon_as_translation_is_on() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &signals::silence(RATE, secs(2.0)));
    assert_eq!(h.service.opened(), 1, "opened without any speech");
    let session = h.service.last().expect("opened");
    assert!(
        session.sent_chunks().len() >= 15,
        "the silence is sent: {} chunks",
        session.sent_chunks().len()
    );
    assert!(session.audio_stream_ends().is_empty());
}

/// Speech, a ten-second pause, speech again: one stream, never ended,
/// with no hole in what the session receives.
#[test]
fn a_ten_second_pause_does_not_end_the_stream() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let first = signals::speech_like(RATE, secs(3.0), 61);
    let pause = signals::silence(RATE, secs(10.0));
    let second = signals::speech_like(RATE, secs(2.0), 62);
    let after = signals::silence(RATE, secs(2.0));
    play(
        &mut h,
        &mut echo,
        &signals::concat(&[&first, &pause, &second, &after]),
    );

    assert_eq!(h.service.opened(), 1, "one session");
    let session = h.service.last().expect("opened");
    assert!(session.audio_stream_ends().is_empty(), "stream ended");
    let log = session.sent_log();
    let longest = log
        .windows(2)
        .map(|w| w[1].at.saturating_duration_since(w[0].at))
        .max()
        .expect("sent");
    assert!(
        longest <= Duration::from_millis(200),
        "nothing sent for {longest:?}"
    );
    // 17 s were played; all of it went out but the last partial chunk.
    let sent = secs(session.sent_samples().len() as f32 / 16_000.0);
    assert!(sent >= secs(16.5), "{sent:?} sent");
}

/// 30 s without speech: the stream ends once the translation is quiet,
/// and once only.
#[test]
fn the_stream_ends_after_a_long_silence() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, secs(3.0), 63);
    let silence = signals::silence(RATE, secs(40.0));
    play(&mut h, &mut echo, &signals::concat(&[&speech, &silence]));

    let session = h.service.last().expect("opened");
    let ends = session.audio_stream_ends();
    assert_eq!(ends.len(), 1, "one stream end");
    let after_speech = ends[0].since_origin().saturating_sub(secs(3.0));
    assert!(
        after_speech >= Duration::from_secs(30) && after_speech <= Duration::from_secs(33),
        "stream ended {after_speech:?} after speech"
    );
}
