//! Pure renewal decisions: switch, time-out and drain rules.

use super::*;
use std::time::Duration;

fn at(ms: u64) -> Timestamp {
    Timestamp::from_origin(Duration::from_millis(ms))
}

fn ready(reason: RenewReason) -> Replacement {
    Replacement {
        session: crate::session::id::SessionIds::default().next_id(),
        reason,
        opened_at: at(0),
        ready_at: Some(at(300)),
    }
}

#[test]
fn wishes_keep_the_most_urgent_reason() {
    let wish = Wish::merge(None, RenewReason::Age, at(5));
    assert_eq!(wish.not_before, at(5));
    let wish = Wish::merge(Some(wish), RenewReason::Config, at(9));
    assert_eq!(wish.reason, RenewReason::Config);
    assert_eq!(wish.not_before, at(5));
    let wish = Wish::merge(Some(wish), RenewReason::GoAway, at(9));
    assert_eq!(wish.reason, RenewReason::Config);
}

#[test]
fn configuration_switches_as_soon_as_ready() {
    let policy = Policy::default();
    let mut speech = Speech::default();
    speech.start();
    let far = at(3_600_000);
    assert!(ready(RenewReason::Config).switch_due(&policy, &speech, at(400), far, true));
    let mut opening = ready(RenewReason::Config);
    opening.ready_at = None;
    assert!(!opening.switch_due(&policy, &speech, at(400), far, true));
}

#[test]
fn age_switches_on_a_pause_or_before_the_deadline() {
    let policy = Policy::default();
    let mut speech = Speech::default();
    speech.start();
    let replacement = ready(RenewReason::Age);
    let deadline = at(60_000);
    assert!(!replacement.switch_due(&policy, &speech, at(1_000), deadline, true));
    assert!(replacement.switch_due(&policy, &speech, at(50_000), deadline, true));
    speech.end(at(1_000));
    assert!(!replacement.switch_due(&policy, &speech, at(1_299), deadline, false));
    assert!(replacement.switch_due(&policy, &speech, at(1_300), deadline, false));
}

#[test]
fn a_pause_switch_waits_for_the_tail_unless_the_deadline_is_near() {
    let policy = Policy::default();
    let mut speech = Speech::default();
    speech.start();
    speech.end(at(1_000));
    let replacement = ready(RenewReason::Age);
    let deadline = at(60_000);
    // A's stream still carries its tail: no switch in this pause.
    assert!(!replacement.switch_due(&policy, &speech, at(3_000), deadline, true));
    assert!(replacement.switch_due(&policy, &speech, at(3_000), deadline, false));
    // Near the deadline the switch is forced, tail or not.
    assert!(replacement.switch_due(&policy, &speech, at(50_000), deadline, true));
    // A configuration change does not wait either.
    assert!(ready(RenewReason::Config).switch_due(&policy, &speech, at(3_000), deadline, true));
}

#[test]
fn opening_replacement_times_out() {
    let policy = Policy::default();
    let mut opening = ready(RenewReason::Age);
    opening.ready_at = None;
    assert!(!opening.timed_out(&policy, at(9_999)));
    assert!(opening.timed_out(&policy, at(10_000)));
}

#[test]
fn drain_ends_after_quiet_or_at_the_limit() {
    let policy = Policy::default();
    let id = crate::session::id::SessionIds::default().next_id();
    let mut drain = Drain::new(id, at(1_000), &policy, true, at(1_000));
    drain.successor_heard();
    // Quiet, but A's last sentence may still come.
    assert!(!drain.done(&policy, at(1_300)));
    assert!(!drain.done(&policy, at(3_999)));
    assert!(drain.done(&policy, at(4_000)));
    drain.heard(at(3_900));
    assert!(!drain.done(&policy, at(4_199)));
    assert!(drain.done(&policy, at(4_200)));
    // A never falls quiet: the drain ends at its limit, 10 s after the
    // switch, and not before.
    for ms in (3_900..=10_900).step_by(100) {
        drain.heard(at(ms));
    }
    assert!(!drain.done(&policy, at(10_999)));
    assert!(drain.done(&policy, at(11_000)));
}

#[test]
fn drain_waits_longer_until_the_successor_has_sound() {
    let policy = Policy::default();
    let id = crate::session::id::SessionIds::default().next_id();
    let mut drain = Drain::new(id, at(1_000), &policy, true, at(1_000));
    drain.heard(at(1_100));
    assert!(!drain.done(&policy, at(1_400)));
    assert!(!drain.done(&policy, at(4_099)));
    assert!(drain.done(&policy, at(4_100)));
    // A's last sentence, late; then B speaks: 300 ms of quiet suffice
    // once the wait after A's stream has passed.
    drain.heard(at(3_800));
    drain.successor_heard();
    assert!(!drain.done(&policy, at(4_099)));
    assert!(drain.done(&policy, at(4_100)));
}

/// B answers fast after a short pause: A is not closed on the first
/// 300 ms of quiet, its last sentence may still be on its way.
#[test]
fn a_fast_successor_does_not_cut_a_late_last_sentence() {
    let policy = Policy::default();
    let id = crate::session::id::SessionIds::default().next_id();
    let mut drain = Drain::new(id, at(1_300), &policy, true, at(1_300));
    drain.successor_heard();
    assert!(!drain.done(&policy, at(1_800)));
    drain.heard(at(2_300));
    assert!(!drain.done(&policy, at(2_600)));
    assert!(!drain.done(&policy, at(4_299)));
    assert!(drain.done(&policy, at(4_300)));
}

/// A stream ended before the switch counts from its end.
#[test]
fn wait_counts_from_the_last_audio_sent() {
    let policy = Policy::default();
    let id = crate::session::id::SessionIds::default().next_id();
    let mut drain = Drain::new(id, at(5_000), &policy, true, at(3_000));
    drain.successor_heard();
    assert!(!drain.done(&policy, at(5_299)));
    assert!(!drain.done(&policy, at(5_999)));
    assert!(drain.done(&policy, at(6_000)));
}

/// Switched during speech: B's sound is not held behind a quiet A, so
/// the output has no gap in the middle of speech.
#[test]
fn switch_during_speech_keeps_the_short_quiet() {
    let policy = Policy::default();
    let id = crate::session::id::SessionIds::default().next_id();
    let mut drain = Drain::new(id, at(1_000), &policy, false, at(1_000));
    drain.heard(at(1_200));
    drain.successor_heard();
    assert!(!drain.done(&policy, at(1_499)));
    assert!(drain.done(&policy, at(1_500)));
}
