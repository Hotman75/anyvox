//! Blocks: their causes, what they close, how they survive switching off
//! and on, and closures never confirmed.

use super::*;

#[test]
fn key_and_configuration_block_without_retry() {
    // The quota is tried again once a minute (`machine_quota_tests.rs`).
    for (reason, cause) in [
        (CloseReason::KeyMissing, BlockCause::KeyMissing),
        (CloseReason::KeyRejected, BlockCause::KeyRejected),
        (
            CloseReason::VerificationRequired,
            BlockCause::VerificationRequired,
        ),
        (CloseReason::BillingStopped, BlockCause::BillingStopped),
        (CloseReason::Configuration, BlockCause::Configuration),
    ] {
        let mut rig = Rig::new();
        rig.send(MachineEvent::Enable);
        rig.send(MachineEvent::SpeechStarted);
        let actions = rig.send(MachineEvent::SessionClosed(s(1), reason));
        assert!(has(&actions, Action::ReportError(cause.error_code())));
        assert_eq!(rig.state(), SessionState::Blocked(cause));
        assert_eq!(rig.machine.output(), OutputRoute::Original, "never muted");
        assert_eq!(rig.machine.route(), SendRoute::Discard);
        let later = rig.tick_to(10 * MIN);
        assert!(later.is_empty(), "no retry: {later:?}");
        rig.send(MachineEvent::SpeechStarted);
        assert_eq!(rig.state(), SessionState::Blocked(cause));
    }
}

#[test]
fn budget_blocks_a_live_session_until_unblocked() {
    let mut rig = Rig::streaming();
    let actions = rig.send(MachineEvent::Block(BlockCause::Budget));
    assert!(has(&actions, Action::Close(s(1))));
    assert!(has(&actions, Action::ReportError(ErrorCode::BudgetReached)));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Budget));
    let actions = rig.send(MachineEvent::Unblock);
    assert!(!has(&actions, Action::Open(s(2))), "S1 still closing");
    assert_eq!(rig.state(), SessionState::Connecting);
    let actions = rig.closed(s(1));
    assert!(has(&actions, Action::Open(s(2))), "still speaking");
    assert_eq!(rig.state(), SessionState::Connecting);
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::SpeechEnded);
    rig.send(MachineEvent::Unblock);
    assert_eq!(rig.state(), SessionState::Dormant);
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::Disable);
    assert_eq!(rig.state(), SessionState::Off);
}

#[test]
fn block_while_connecting_or_backing_off() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.send(MachineEvent::Block(BlockCause::Budget));
    assert!(has(&actions, Action::Close(s(1))));
    rig.closed(s(1));
    rig.send(MachineEvent::Unblock);
    rig.send(MachineEvent::SpeechStarted);
    rig.send(MachineEvent::SessionClosed(s(2), CloseReason::Network));
    rig.send(MachineEvent::Block(BlockCause::Quota));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
}

#[test]
fn a_closure_never_confirmed_is_forgotten() {
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::Unblock);
    assert_eq!(rig.machine.sessions_in_use(), 1, "S1 closing");
    assert!(
        rig.tick_to(4_900)
            .iter()
            .all(|a| !matches!(a, Action::Open(_)))
    );
    let actions = rig.tick_to(5_000);
    assert!(has(&actions, Action::Open(s(2))));
    assert!(!rig.machine.is_closing(s(1)));
}

#[test]
fn block_cause_survives_switching_off_and_on() {
    // Blocked, switched off, switched on: blocked again.
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::Disable);
    assert_eq!(rig.state(), SessionState::Off);
    let actions = rig.send(MachineEvent::Enable);
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Budget));
    rig.closed(s(1));
    let actions = rig.send(MachineEvent::Unblock);
    assert!(has(&actions, Action::Open(s(2))), "still speaking");
}

#[test]
fn block_right_after_switching_off_is_reported_and_kept() {
    let mut rig = Rig::streaming();
    let actions = rig.send(MachineEvent::Disable);
    assert!(has(&actions, Action::Close(s(1))));
    let actions = rig.send(MachineEvent::Block(BlockCause::KeyRejected));
    assert!(has(
        &actions,
        Action::ReportError(ErrorCode::ApiKeyRejected)
    ));
    assert_eq!(rig.state(), SessionState::Off);
    rig.send(MachineEvent::Enable);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::KeyRejected));
}

#[test]
fn block_while_off_is_reported_and_kept_until_unblocked() {
    let mut rig = Rig::new();
    let actions = rig.send(MachineEvent::Block(BlockCause::Quota));
    assert_eq!(actions, [Action::ReportError(ErrorCode::QuotaExceeded)]);
    assert_eq!(rig.state(), SessionState::Off);
    rig.send(MachineEvent::Enable);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    rig.send(MachineEvent::SpeechStarted);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    assert_eq!(rig.machine.output(), OutputRoute::Original, "never muted");

    // Unblocked while off: switching on works again.
    rig.send(MachineEvent::Disable);
    rig.send(MachineEvent::Unblock);
    let actions = rig.send(MachineEvent::Enable);
    assert!(has(&actions, Action::Open(s(1))), "speaking");
}

#[test]
fn a_new_cause_replaces_the_old_one() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::Block(BlockCause::Budget));
    assert!(rig.send(MachineEvent::Block(BlockCause::Budget)).is_empty());
    let actions = rig.send(MachineEvent::Block(BlockCause::KeyMissing));
    assert_eq!(actions, [Action::ReportError(ErrorCode::ApiKeyMissing)]);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::KeyMissing));
}
