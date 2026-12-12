//! "Try my voice" sentence cut at its limit while the user still speaks:
//! the end of speech is reported to the session at once, so the stream's
//! tail runs during the playback and no silence goes to the service once
//! the playback is over.

mod engine_support;

use anyvox_core::api::try_voice::TryVoicePhase;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_testkit::signals;
use engine_support::try_voice::{echo, secs, trying};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

#[test]
fn a_sentence_cut_while_speaking_sends_no_silence_after_its_playback() {
    let mut h = trying();
    let mut echo = echo();
    // Speech-like: a steady tone would be learnt as background noise.
    let speech = signals::speech_like(RATE, secs(31.0), 7);
    let after = signals::silence(RATE, secs(40.0));
    let signal = signals::concat(&[&speech, &after]);
    let mut playing_since = None;
    let mut playing_until = None;
    for block in signal.chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step(block);
        let playing = h.snapshot().try_voice.phase == TryVoicePhase::Playing;
        if playing && playing_since.is_none() {
            playing_since = Some(h.now());
        }
        if !playing && playing_since.is_some() && playing_until.is_none() {
            playing_until = Some(h.now());
        }
    }
    let since = playing_since.expect("the sentence plays");
    let until = playing_until.expect("the playback ends");
    assert!(h.snapshot().try_voice.too_long, "cut at the limit");

    let sessions = h.service.sessions();
    let late: Vec<_> = sessions
        .iter()
        .flat_map(|s| s.sent_log())
        .filter(|c| c.at >= until)
        .map(|c| c.at)
        .collect();
    assert!(late.is_empty(), "silence sent after the playback: {late:?}");
    let ends: Vec<_> = sessions
        .iter()
        .flat_map(|s| s.audio_stream_ends())
        .collect();
    assert!(
        ends.iter().any(|end| *end >= since && *end < until),
        "the stream ended during the playback: {ends:?}"
    );
}
