//! J1-15: during a renewal both sessions feed the single playback buffer of
//! the outbound chain, and the cable hears session A to its end, then B.
//! J1-8: a switch made in a pause leaves B untouched until the next speech;
//! a language change made while speaking plays B once A has been quiet for
//! `drain_successor_quiet` (1.5 s: a gap is better than a cut), with no gap
//! over that quiet and a margin.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
/// Answer amplitude of each session, in opening order.
const LEVELS: [f32; 5] = [0.15, 0.3, 0.45, 0.6, 0.75];

/// `policy` with a fixed 300 ms send tail. A switch in a pause waits for
/// the end of A's tail; these tests are about A's drain after a switch on
/// a short pause, so the tail must end within it (the adaptive tail itself
/// is tested in `engine_tail.rs`).
fn short_tail(policy: Policy) -> Policy {
    let tail = Duration::from_millis(300);
    Policy {
        speech_tail: tail,
        first_audio_wait: tail,
        tail_max: tail,
        ..policy
    }
}

/// Session whose answer a block carries, if it is a whole answer block.
fn session_of(peak: f32) -> Option<usize> {
    LEVELS.iter().position(|level| (peak - level).abs() < 0.03)
}

/// Renewals during a monologue: each session's answers are played in
/// full before the next session's, nothing is lost.
#[test]
fn cable_plays_each_session_after_the_previous_one() {
    // Renew after 4 s, a session lasting 12 s: each switch happens during
    // the monologue, on a pause or 2 s before the session's end.
    let policy = Policy {
        renew_at_age: Duration::from_secs(4),
        assumed_lifetime: Duration::from_secs(12),
        switch_margin: Duration::from_secs(2),
        ..Policy::default()
    };
    let mut h = Harness::with_policy(policy);
    let mut echo = Echo::new(Duration::from_millis(500), LEVELS.to_vec());
    // Silence is answered with silence, as the service does: A, fed
    // silence after the switch, falls quiet.
    echo.answer_silence = false;
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(14), 11);
    let after = signals::silence(RATE, Duration::from_secs(4));
    h.run_with(&signals::concat(&[&speech, &after]), |h| echo.serve(h));

    let opened = h.service.opened();
    assert!((2..=LEVELS.len()).contains(&opened), "{opened} sessions");
    let order: Vec<usize> = block_peaks(&h.played())
        .into_iter()
        .filter_map(session_of)
        .collect();
    assert!(
        order.windows(2).all(|w| w[0] <= w[1]),
        "a session played after its successor"
    );
    for session in 0..opened.min(2) {
        let blocks = order.iter().filter(|s| **s == session).count();
        assert!(blocks > 100, "session {session}: {blocks} blocks");
    }
    let sessions = h.service.sessions();
    assert!(sessions[0].closed_by_client(), "A closed after its drain");
    assert_eq!(h.snapshot().outbound.dropped_translation, 0);
}

/// Speech in two-second phrases with one-second pauses: renewals switch on
/// a pause. The service answers silence with silence and finishes A's last
/// sentence a full second after A's stream ended, well after the 300 ms of
/// quiet that used to end the drain: that sentence is still played, nothing
/// is refused or dropped.
#[test]
fn late_last_sentence_of_a_is_played() {
    let policy = short_tail(Policy {
        renew_at_age: Duration::from_secs(4),
        assumed_lifetime: Duration::from_secs(30),
        ..Policy::default()
    });
    let mut h = Harness::with_policy(policy);
    let mut echo = Echo::new(Duration::from_millis(800), LEVELS.to_vec());
    echo.answer_silence = false;
    echo.final_delay = Some(Duration::from_secs(1));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let pause = signals::silence(RATE, Duration::from_secs(1));
    let mut parts = vec![signals::silence(RATE, Duration::from_millis(500))];
    for seed in 0..5 {
        parts.push(signals::speech_like(
            RATE,
            Duration::from_secs(2),
            40 + seed,
        ));
        parts.push(pause.clone());
    }
    parts.push(signals::silence(RATE, Duration::from_secs(4)));
    let parts: Vec<&[f32]> = parts.iter().map(Vec::as_slice).collect();
    h.run_with(&signals::concat(&parts), |h| echo.serve(h));

    assert!(h.service.opened() >= 2, "renewed");
    let a = &h.service.sessions()[0];
    assert!(a.closed_by_client(), "A closed after its drain");
    assert_eq!(echo.lost, 0, "answers refused by a closed session");
    assert_eq!(h.snapshot().outbound.dropped_translation, 0);

    let loud_chunks = a
        .sent_chunks()
        .iter()
        .filter(|c| c.iter().any(|s| s.unsigned_abs() >= 300))
        .count();
    let a_blocks = block_peaks(&h.played())
        .into_iter()
        .filter(|peak| session_of(*peak) == Some(0))
        .count();
    assert!(
        a_blocks >= loud_chunks * 9,
        "{a_blocks} blocks of A played for {loud_chunks} chunks of speech"
    );
}

/// Phrases with short pauses: the switch happens on a 300 ms pause (950 ms
/// of silence, 600 ms of it still speech for the detector's release),
/// speech resumes at once and B has sound waiting before A's last sentence,
/// which the service finishes a second after A's stream ended. A is not
/// closed on the first quiet: its end is played, before any of B, and
/// nothing is refused or dropped.
#[test]
fn fast_successor_does_not_cut_a_after_a_short_pause() {
    let policy = short_tail(Policy {
        renew_at_age: Duration::from_secs(4),
        assumed_lifetime: Duration::from_secs(30),
        ..Policy::default()
    });
    let mut h = Harness::with_policy(policy);
    let mut echo = Echo::new(Duration::from_millis(800), LEVELS.to_vec());
    echo.answer_silence = false;
    echo.final_delay = Some(Duration::from_secs(1));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let pause = signals::silence(RATE, Duration::from_millis(950));
    let mut parts = vec![signals::silence(RATE, Duration::from_millis(500))];
    for seed in 0..6 {
        parts.push(signals::speech_like(
            RATE,
            Duration::from_secs(2),
            60 + seed,
        ));
        parts.push(pause.clone());
    }
    parts.push(signals::silence(RATE, Duration::from_secs(5)));
    let parts: Vec<&[f32]> = parts.iter().map(Vec::as_slice).collect();
    h.run_with(&signals::concat(&parts), |h| echo.serve(h));

    assert!(h.service.opened() >= 2, "renewed");
    let a = &h.service.sessions()[0];
    assert!(a.closed_by_client(), "A closed after its drain");
    assert_eq!(echo.lost, 0, "answers refused by a closed session");
    assert_eq!(h.snapshot().outbound.dropped_translation, 0);

    let order: Vec<usize> = block_peaks(&h.played())
        .into_iter()
        .filter_map(session_of)
        .collect();
    assert!(
        order.windows(2).all(|w| w[0] <= w[1]),
        "a session played after its successor"
    );
    let loud_chunks = a
        .sent_chunks()
        .iter()
        .filter(|c| c.iter().any(|s| s.unsigned_abs() >= 300))
        .count();
    let a_blocks = order.iter().filter(|s| **s == 0).count();
    assert!(
        a_blocks >= loud_chunks * 9,
        "{a_blocks} blocks of A played for {loud_chunks} chunks of speech"
    );
    assert!(order.contains(&1), "B played after A");
}

/// One phrase, then silence: the renewal switches on the pause, which ends
/// the phrase with A's stream. B receives no audio and no end of stream
/// (the speech tail went to no one), and is left for the next speech.
#[test]
fn switch_in_a_pause_sends_nothing_to_b() {
    let policy = Policy {
        renew_at_age: Duration::from_secs(2),
        assumed_lifetime: Duration::from_secs(30),
        ..Policy::default()
    };
    let mut h = Harness::with_policy(policy);
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(3), 31);
    let after = signals::silence(RATE, Duration::from_secs(5));
    h.run(&signals::concat(&[&speech, &after]));

    let sessions = h.service.sessions();
    assert!(sessions.len() >= 2, "renewed");
    assert_eq!(sessions[0].audio_stream_ends().len(), 1, "A's phrase ended");
    assert!(
        sessions[1].sent_chunks().is_empty(),
        "speech tail sent to B"
    );
    assert!(
        sessions[1].audio_stream_ends().is_empty(),
        "B's stream ended without starting"
    );
}

/// Language changed while speaking: B takes over at once, its translation
/// plays as soon as A's has been quiet for `drain_successor_quiet` (1.5 s,
/// fed silence meanwhile so that its last sentence is not cut: a gap is
/// better than a cut), not `drain_wait` (3 s) later; the output has no gap
/// over that quiet and a margin from A's first answer to B's last, and
/// nothing is lost.
#[test]
fn language_change_while_speaking_plays_b_without_a_gap() {
    let mut h = Harness::new();
    let mut echo = Echo::new(Duration::from_millis(500), LEVELS.to_vec());
    // Silence is answered with silence, as the service does: A, fed
    // silence after the switch, falls quiet.
    echo.answer_silence = false;
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_with(
        &signals::speech_like(RATE, Duration::from_secs(3), 51),
        |h| echo.serve(h),
    );
    let change = h.played().len() / BLOCK_SAMPLES;
    h.command(EngineCommand::SetLanguages(LanguagePair {
        mine: LanguageCode::new("fr").expect("valid code"),
        theirs: LanguageCode::new("de").expect("valid code"),
    }));
    let more = signals::speech_like(RATE, Duration::from_secs(4), 52);
    let after = signals::silence(RATE, Duration::from_secs(3));
    h.run_with(&signals::concat(&[&more, &after]), |h| echo.serve(h));

    assert_eq!(h.service.opened(), 2, "B opened for the new language");
    let peaks = block_peaks(&h.played());
    let first_a = peaks.iter().position(|p| session_of(*p) == Some(0));
    let first_b = peaks.iter().position(|p| session_of(*p) == Some(1));
    let last_b = peaks.iter().rposition(|p| session_of(*p) == Some(1));
    let (Some(first_a), Some(first_b), Some(last_b)) = (first_a, first_b, last_b) else {
        panic!("A and B both played");
    };
    // Measured: 2.44 s (the echo's 500 ms latency, A's last answers, then
    // its 1.5 s quiet); bound with a margin, below `drain_wait` after them.
    assert!(
        first_b < change + 270,
        "B played {} ms after the change",
        (first_b - change) * 10
    );
    let longest_gap = peaks[first_a..=last_b]
        .split(|peak| *peak >= 0.1)
        .map(<[f32]>::len)
        .max()
        .unwrap_or(0);
    // A's quiet (1.5 s) heard as a gap at most (measured: 1.19 s, the
    // playback buffer absorbing part of it), plus one 100 ms margin.
    assert!(longest_gap <= 160, "{} ms gap", longest_gap * 10);
    // Only answers of zeros to the silence fed to A at the very end of its
    // drain may come after it closed.
    assert_eq!(echo.lost_sound, 0, "answers refused by a closed session");
}
