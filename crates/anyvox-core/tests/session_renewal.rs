//! J1-8: make-before-break renewal and configuration change on fake time.

mod session_support;

use std::time::Duration;

use anyvox_core::pipeline::send_gating::SendGating;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::supervisor::SupervisorOutput;
use session_support::{MINUTE, Sim, config, conversation};

/// Longest gap allowed inside an utterance: 1.6 s. At a switch made during
/// speech, the replacement's translation, already heard, waits for the
/// replaced session to fall quiet for `drain_successor_quiet` (1.5 s, fed
/// silence meanwhile so that its last words are not cut: a gap is better
/// than a cut), plus up to one 100 ms tick of the simulation.
const GAP_MAX_MS: u64 = 1_600;

fn gap_max_ms() -> u64 {
    let quiet = Policy::default().drain_successor_quiet;
    assert!(quiet <= Duration::from_millis(1_500), "{quiet:?}");
    GAP_MAX_MS
}

/// Three hours of conversation: two hours without long silences (renewals
/// at 55 and 110 min), then an hour with silences long enough to close the
/// idle session. No gap inside an utterance beyond a switch's
/// (`gap_max_ms`), nothing lost.
#[test]
fn three_hours_of_speech_without_output_gap() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    let script = |_: usize, now: u64| {
        if now < 120 * MINUTE {
            conversation(now, 8_000, 1_500)
        } else {
            // 3 min of conversation, then 2 min of silence.
            now % (5 * MINUTE) < 3 * MINUTE && conversation(now, 8_000, 1_500)
        }
    };
    sim.run_until(180 * MINUTE, &script);
    sim.settle();
    let dir = &sim.dirs[0];

    // About 2 h 10 min of speech, in 100 ms chunks.
    assert!(dir.spoken() > 75_000, "{} chunks", dir.spoken());
    dir.assert_complete();
    assert!(
        dir.longest_gap() <= gap_max_ms(),
        "gap of {} ms",
        dir.longest_gap()
    );
    assert!(sim.max_open <= 2, "{} sessions open", sim.max_open);
    assert!(
        !dir.outputs
            .iter()
            .any(|o| matches!(o, SupervisorOutput::Error(_))),
        "no error"
    );
    // Two renewals, then one session per conversation burst.
    assert!(sim.service.opens.len() >= 3 + 11, "{:?}", sim.service.opens);
    assert!(sim.service.opens[1] > 55 * MINUTE && sim.service.opens[1] < 56 * MINUTE);
    assert!(sim.service.opens[2] > 110 * MINUTE && sim.service.opens[2] < 111 * MINUTE);
    // No session reached the service's deadline.
    for number in 1..sim.service.opens.len() {
        assert!(sim.service.session(number).closed_by_client(), "S{number}");
    }
}

/// A monologue with no pause: the switch is forced ten seconds before the
/// session's end, with no gap beyond the switch's (`gap_max_ms`).
#[test]
fn renewal_in_a_monologue_switches_before_the_deadline() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(62 * MINUTE, &|_, _| true);
    sim.settle();
    let dir = &sim.dirs[0];

    dir.assert_complete();
    assert!(
        dir.longest_gap() <= gap_max_ms(),
        "gap of {} ms",
        dir.longest_gap()
    );
    assert_eq!(dir.translating_sessions(), [1, 2]);
    let first = sim.service.session(1);
    assert!(first.closed_by_client(), "closed before the deadline");
    let ended = first.audio_stream_ends();
    assert_eq!(ended.len(), 1);
    // A's stream ends once its drain is over, `drain_successor_quiet`
    // after its last sound at the earliest.
    let ended_ms = ended[0].since_origin().as_millis();
    assert!(
        ended_ms < 58 * u128::from(MINUTE) - 9_000 + u128::from(gap_max_ms()),
        "switched at {ended_ms} ms"
    );
    assert!(sim.max_open <= 2);
}

/// Changing the language mid-utterance goes through the same path: the
/// new session gets the new language and takes over once the old one has
/// been quiet for `drain_successor_quiet`, nothing lost.
#[test]
fn language_change_without_gap() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    let talking = |_: usize, _: u64| true;
    sim.run_until(30_000, &talking);
    sim.dirs[0].sup.set_config(config("fr"));
    sim.run_until(60_000, &talking);
    sim.settle();
    let dir = &sim.dirs[0];

    assert_eq!(sim.service.session(2).config(), config("fr"));
    assert_eq!(dir.translating_sessions(), [1, 2]);
    dir.assert_complete();
    assert!(
        dir.longest_gap() <= gap_max_ms(),
        "gap of {} ms",
        dir.longest_gap()
    );
    let switch = dir
        .played
        .iter()
        .find(|p| p.session == 2)
        .expect("translated by the new session");
    // 1.5 s plus the 400 ms configuration debounce and the old session's
    // final quiet.
    let heard_by = 31_900 + gap_max_ms();
    assert!(
        switch.at < heard_by,
        "new language heard at {} ms",
        switch.at
    );
    assert!(sim.service.session(1).closed_by_client());
    assert!(sim.max_open <= 2);
}

/// Setting the same configuration again changes nothing.
#[test]
fn same_configuration_opens_nothing() {
    let mut sim = Sim::new(1);
    sim.dirs[0].sup.enable();
    sim.run_until(5_000, &|_, _| true);
    sim.dirs[0].sup.set_config(config("en"));
    sim.run_until(10_000, &|_, _| true);
    assert_eq!(sim.service.opens.len(), 1);
}

/// Both directions renew at the same time: the shared slot keeps the total
/// at three sessions, and both renew with no gap beyond a switch's.
#[test]
fn two_directions_never_exceed_three_sessions() {
    let mut sim = Sim::new(2);
    for dir in &mut sim.dirs {
        dir.sup.enable();
    }
    sim.run_until(70 * MINUTE, &|i, now| {
        conversation(now + i as u64 * 3_000, 8_000, 1_500)
    });

    sim.settle();
    assert!(sim.max_open <= 3, "{} sessions open", sim.max_open);
    for dir in &sim.dirs {
        dir.assert_complete();
        assert!(
            dir.longest_gap() <= gap_max_ms(),
            "gap of {} ms",
            dir.longest_gap()
        );
        assert_eq!(dir.translating_sessions().len(), 2, "renewed once");
    }
}

/// J2-3: two directions in conversation for two virtual hours: each renews
/// twice, one renewal at a time, never more than three sessions open.
#[test]
fn two_directions_for_two_hours_never_exceed_three_sessions() {
    let mut sim = Sim::new(2);
    for dir in &mut sim.dirs {
        dir.sup.enable();
    }
    sim.run_until(120 * MINUTE, &|i, now| {
        conversation(now + i as u64 * 3_000, 8_000, 1_500)
    });

    sim.settle();
    assert!(sim.max_open <= 3, "{} sessions open", sim.max_open);
    for dir in &sim.dirs {
        dir.assert_complete();
        assert!(
            dir.longest_gap() <= gap_max_ms(),
            "gap of {} ms",
            dir.longest_gap()
        );
        assert_eq!(dir.translating_sessions().len(), 3, "renewed twice");
    }
}

/// Both directions sending continuously (the "listen" mode, as in a call
/// translated both ways) renew while each replaced session is fed silence
/// for its drain: the shared slot still keeps the total at three sessions,
/// counting those slow to close, and nothing is lost.
#[test]
fn continuous_directions_draining_never_exceed_three_sessions() {
    let mut sim = Sim::with_slow_close(2, Duration::from_secs(1));
    for dir in &mut sim.dirs {
        dir.sup.set_gating(SendGating::Continuous);
        dir.sup.enable();
    }
    sim.run_until(70 * MINUTE, &|i, now| {
        conversation(now + i as u64 * 3_000, 8_000, 1_500)
    });
    for dir in &mut sim.dirs {
        dir.sup.set_config(config("fr"));
    }
    sim.run_until(71 * MINUTE, &|i, now| {
        conversation(now + i as u64 * 3_000, 8_000, 1_500)
    });

    sim.settle();
    assert!(sim.max_open <= 3, "{} sessions open", sim.max_open);
    assert!(
        sim.max_in_use() <= 3,
        "{} sessions in use",
        sim.max_in_use()
    );
    for dir in &sim.dirs {
        dir.assert_complete();
        assert_eq!(
            dir.translating_sessions().len(),
            3,
            "renewed by age, then for the language"
        );
    }
}
