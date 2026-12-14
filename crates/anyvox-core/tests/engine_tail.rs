//! Adaptive send tail: silence keeps going to the session after speech
//! while its translation still has sound, so a service that translates
//! only while it receives audio (an unconfirmed hypothesis) says the whole
//! sentence.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::ports::clock::Timestamp;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
/// Worst latency of the first translated audio measured on the service.
const LATENCY: Duration = Duration::from_millis(2_700);

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// One second of quiet, 4.4 s of speech, then a pause longer than the
/// tail's limit, as in the recording that showed the cut (speech from 1.1
/// to 5.5 s).
fn phrase() -> (Vec<f32>, Duration) {
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(4.4), 21);
    let pause = signals::silence(RATE, secs(22.0));
    (signals::concat(&[&quiet, &speech, &pause]), secs(5.4))
}

/// Runs `phrase()` with translation on, answered by `echo`; returns the
/// instants of the single stream end and of the last chunk sent.
fn run(echo: &mut Echo) -> (Timestamp, Timestamp) {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let (signal, _) = phrase();
    h.run_with(&signal, |h| echo.serve(h));
    assert_eq!(h.service.opened(), 1);
    let session = h.service.last().expect("opened");
    let ends = session.audio_stream_ends();
    assert_eq!(ends.len(), 1, "one stream end");
    let last = session.sent_log().last().expect("speech sent").at;
    assert!(last <= ends[0], "nothing sent after the end of the stream");
    (ends[0], last)
}

fn after_speech(at: Timestamp) -> Duration {
    at.since_origin().saturating_sub(phrase().1)
}

/// Translated 2.7 s late, answers only while the session receives: the
/// fixed 2 s tail lost the last words; the adaptive tail keeps sending
/// silence until the last answer with sound has come.
#[test]
fn the_end_of_the_sentence_is_translated() {
    let mut echo = Echo::new(LATENCY, vec![0.5]);
    echo.answer_silence = false;
    echo.starve_on_end = true;
    let (end, last_sent) = run(&mut echo);
    assert_eq!(echo.starved, 0, "answers with sound lost at the end");
    // Cost: the latency, the detector's release (600 ms) and `tail_quiet`
    // (2 s), no more.
    let tail = after_speech(end);
    assert!(
        tail >= Duration::from_secs(2) && tail <= Duration::from_millis(5_300),
        "stream ended {tail:?} after speech"
    );
    // The session hears silence up to the end of the stream, not a stop
    // in sending first.
    let gap = end.saturating_duration_since(last_sent);
    assert!(
        gap <= Duration::from_millis(200),
        "nothing sent for {gap:?} before the end"
    );
}

/// A translation that never falls quiet does not keep the stream open for
/// ever: the tail stops 20 s after the end of speech.
#[test]
fn endless_sound_stops_the_tail_at_its_limit() {
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    echo.answer_silence = true;
    let (end, _) = run(&mut echo);
    let tail = after_speech(end);
    // The machine counts from the detector's release (up to 600 ms late).
    assert!(
        tail >= Duration::from_secs(20) && tail <= Duration::from_millis(20_800),
        "stream ended {tail:?} after speech"
    );
}

/// "Yes": half a second of speech, answered 2.7 s later by a service that
/// translates only while it receives audio. Quiet after the 2 s tail
/// proved nothing: the stream stays open until the answer has come.
#[test]
fn a_short_phrase_answered_late_is_translated() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = Echo::new(LATENCY, vec![0.5]);
    echo.answer_silence = false;
    echo.starve_on_end = true;
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(0.5), 23);
    let pause = signals::silence(RATE, secs(8.0));
    h.run_with(&signals::concat(&[&quiet, &speech, &pause]), |h| {
        echo.serve(h);
    });
    let session = h.service.last().expect("opened");
    assert_eq!(session.audio_stream_ends().len(), 1, "one stream end");
    assert_eq!(echo.starved, 0, "the short answer was lost");
    assert!(block_peaks_heard(&h) > 0, "the answer reached the cable");
}

/// The session becomes ready only after the phrase: the held audio goes
/// out in a burst, and its translation, 2.7 s later, still comes while the
/// session receives silence.
#[test]
fn a_late_connection_still_gets_the_whole_sentence_translated() {
    let mut h = Harness::new();
    h.service.set_open_behavior(OpenBehavior::Pending);
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = Echo::new(LATENCY, vec![0.5]);
    echo.answer_silence = false;
    echo.starve_on_end = true;
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(2.0), 24);
    let pause = signals::silence(RATE, secs(10.0));
    let ready_at = Duration::from_millis(3_500);
    let mut ready = false;
    h.run_with(&signals::concat(&[&quiet, &speech, &pause]), |h| {
        if !ready && h.now().since_origin() >= ready_at {
            let session = h.service.last().expect("opening");
            assert!(session.emit(SessionEvent::Ready));
            ready = true;
        }
        echo.serve(h);
    });
    assert!(ready);
    assert_eq!(h.service.opened(), 1);
    let session = h.service.last().expect("opened");
    let ends = session.audio_stream_ends();
    assert_eq!(ends.len(), 1, "one stream end");
    assert_eq!(echo.starved, 0, "answers with sound lost at the end");
    let first_sent = session.sent_log().first().expect("held audio sent").at;
    assert!(
        first_sent.since_origin() >= ready_at,
        "the speech was held until the session was ready"
    );
}

/// Number of blocks with sound played on the cable.
fn block_peaks_heard(h: &Harness) -> usize {
    engine_support::block_peaks(&h.played())
        .into_iter()
        .filter(|peak| *peak > 0.01)
        .count()
}
