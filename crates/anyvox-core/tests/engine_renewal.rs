//! J1-15: during a renewal both sessions feed the single playback buffer of
//! the outbound chain, and the cable hears session A to its end, then B.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
/// Answer amplitude of each session, in opening order.
const LEVELS: [f32; 5] = [0.15, 0.3, 0.45, 0.6, 0.75];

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
    let policy = Policy {
        renew_at_age: Duration::from_secs(4),
        assumed_lifetime: Duration::from_secs(30),
        ..Policy::default()
    };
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
