//! Quota block: one attempt per [`Policy::quota_retry`] at most, only while
//! speech waits, never a retry loop, and the error reported once.

use super::*;

fn opens(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|a| matches!(a, Action::Open(_)))
        .count()
}

/// Speaking, the first session refused for quota at `now`.
fn quota_blocked() -> Rig {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Quota));
    assert!(has(&actions, Action::ReportError(ErrorCode::QuotaExceeded)));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    rig
}

#[test]
fn quota_is_tried_again_once_a_minute_while_speaking() {
    let mut rig = quota_blocked();
    let actions = rig.tick_to(MIN - 100);
    assert_eq!(opens(&actions), 0, "no attempt before a minute");
    let actions = rig.tick_to(MIN);
    assert!(has(&actions, Action::Open(s(2))));
    assert_eq!(rig.state(), SessionState::Connecting);

    // Refused again: blocked again, the error not repeated.
    let actions = rig.send(MachineEvent::SessionClosed(s(2), CloseReason::Quota));
    assert!(
        !actions.iter().any(|a| matches!(a, Action::ReportError(_))),
        "{actions:?}"
    );
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));

    // Ten minutes of refusals: ten attempts at most.
    let mut attempts = 1;
    for minute in 2..=11 {
        let actions = rig.tick_to(minute * MIN);
        let opened = opens(&actions);
        assert!(opened <= 1, "minute {minute}: {opened} attempts");
        attempts += opened;
        if let Some(Action::Open(id)) = actions.iter().find(|a| matches!(a, Action::Open(_))) {
            rig.send(MachineEvent::SessionClosed(*id, CloseReason::Quota));
        }
    }
    assert!(attempts <= 11, "{attempts} attempts in eleven minutes");
}

#[test]
fn quota_attempt_waits_for_speech_and_a_ready_session_lifts_the_block() {
    let mut rig = quota_blocked();
    rig.send(MachineEvent::SpeechEnded);
    let actions = rig.tick_to(5 * MIN);
    assert_eq!(opens(&actions), 0, "nothing to translate, no attempt");
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));

    let actions = rig.send(MachineEvent::SpeechStarted);
    let actions = [actions, rig.tick_to(5 * MIN + 100)].concat();
    assert!(has(&actions, Action::Open(s(2))), "{actions:?}");
    rig.send(MachineEvent::SessionReady(s(2)));
    assert_eq!(rig.state(), SessionState::Streaming);
    assert_eq!(rig.machine.block_cause(), None);

    // A later quota refusal is a new block, reported again.
    let actions = rig.send(MachineEvent::SessionClosed(s(2), CloseReason::Quota));
    assert!(has(&actions, Action::ReportError(ErrorCode::QuotaExceeded)));
}

#[test]
fn other_blocks_are_never_tried_again() {
    for cause in [
        BlockCause::KeyMissing,
        BlockCause::KeyRejected,
        BlockCause::VerificationRequired,
        BlockCause::BillingStopped,
        BlockCause::Budget,
        BlockCause::Configuration,
    ] {
        let mut rig = Rig::new();
        rig.send(MachineEvent::Enable);
        rig.send(MachineEvent::SpeechStarted);
        rig.send(MachineEvent::Block(cause));
        rig.closed(s(1));
        let actions = rig.tick_to(10 * MIN);
        assert_eq!(opens(&actions), 0, "{cause:?}");
        assert_eq!(rig.state(), SessionState::Blocked(cause));
    }
}

#[test]
fn an_attempt_of_the_other_direction_restarts_the_wait() {
    let mut rig = quota_blocked();
    // The other direction tried at half a minute: one attempt per minute
    // for the key, so this one waits until a minute after that.
    rig.tick_to(MIN / 2);
    let actions = rig.send(MachineEvent::QuotaRetriedElsewhere);
    assert_eq!(opens(&actions), 0);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    let actions = rig.tick_to(MIN + MIN / 2 - 100);
    assert_eq!(opens(&actions), 0, "too soon after the other's attempt");
    let actions = rig.tick_to(MIN + MIN / 2);
    assert_eq!(opens(&actions), 1);
}
