//! The service during the user's pause: a session opening when resumed
//! gets nothing of the aside, a lost or refused session is no failure, a
//! renewal closes the session instead of replacing it, a backoff keeps its
//! delay, and a block never lets the original voice out.

use super::hold::idle;
use super::*;

fn sends(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, Action::Route(SendRoute::Send(_))))
}

fn reports(actions: &[Action]) -> bool {
    actions.iter().any(|a| matches!(a, Action::ReportError(_)))
}

/// Translation on, speech started: S1 opening.
fn opening() -> Rig {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    let actions = rig.send(MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(1))));
    assert_eq!(rig.machine.route(), SendRoute::Hold);
    rig
}

#[test]
fn resumed_while_opening_the_end_of_the_aside_is_not_sent() {
    let mut rig = opening();
    let mut actions = rig.at(100, MachineEvent::Pause);
    actions.extend(rig.at(200, MachineEvent::SpeechStarted));
    actions.extend(rig.at(500, MachineEvent::Resume));
    assert_eq!(rig.machine.route(), SendRoute::Discard, "nothing held");
    actions.extend(rig.tick_to(800));
    actions.extend(rig.at(900, MachineEvent::SessionReady(s(1))));
    assert_eq!(rig.state(), SessionState::Idle);
    assert!(!rig.machine.awaits_held_audio());
    actions.extend(rig.at(1_000, MachineEvent::SpeechEnded));
    actions.extend(rig.tick_to(2_000));
    assert!(!sends(&actions), "{actions:?}");
    // The next speech goes out at once.
    let actions = rig.at(2_100, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
}

#[test]
fn resumed_while_opening_the_next_speech_is_held_as_usual() {
    let mut rig = opening();
    rig.at(100, MachineEvent::Pause);
    rig.at(500, MachineEvent::Resume);
    rig.at(600, MachineEvent::SpeechStarted);
    assert_eq!(rig.machine.route(), SendRoute::Hold);
    let actions = rig.at(900, MachineEvent::SessionReady(s(1)));
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
    assert!(rig.machine.awaits_held_audio());
}

#[test]
fn a_session_lost_during_the_pause_is_no_failure() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    let actions = rig.at(
        8_000,
        MachineEvent::SessionClosed(s(1), CloseReason::Network),
    );
    assert!(!reports(&actions), "{actions:?}");
    assert_eq!(rig.state(), SessionState::Dormant);
    assert!(rig.machine.is_paused());
    // No backoff: the next speech after the resume opens at once.
    rig.at(9_000, MachineEvent::Resume);
    let actions = rig.at(9_100, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(2))));
}

#[test]
fn an_opening_refused_or_too_slow_during_the_pause_is_no_failure() {
    let mut rig = opening();
    rig.at(100, MachineEvent::Pause);
    let actions = rig.at(200, MachineEvent::SessionClosed(s(1), CloseReason::Offline));
    assert!(!reports(&actions));
    assert_eq!(rig.state(), SessionState::Dormant);

    let mut rig = opening();
    rig.at(100, MachineEvent::Pause);
    let timeout = Policy::default().connect_timeout.as_millis() as u64;
    let actions = rig.tick_to(timeout + 100);
    assert!(has(&actions, Action::Close(s(1))));
    assert!(!reports(&actions));
    assert_eq!(rig.state(), SessionState::Dormant);
    rig.closed(s(1));
    rig.send(MachineEvent::Resume);
    let actions = rig.at(timeout + 200, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(2))));
}

#[test]
fn a_backoff_keeps_its_delay_through_the_pause() {
    let mut rig = opening();
    let actions = rig.at(100, MachineEvent::SessionClosed(s(1), CloseReason::Network));
    assert!(reports(&actions));
    assert_eq!(rig.state(), SessionState::Backoff);
    rig.at(200, MachineEvent::Pause);
    assert_eq!(rig.state(), SessionState::Backoff);
    assert_eq!(rig.machine.route(), SendRoute::Discard);
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
}

#[test]
fn blocked_while_paused_the_original_voice_stays_off() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.at(100, MachineEvent::Pause);
    rig.at(200, MachineEvent::Block(BlockCause::Quota));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
    rig.at(300, MachineEvent::Resume);
    assert_eq!(rig.machine.output(), OutputRoute::Original);
}

#[test]
fn a_renewal_due_during_the_pause_closes_the_session_instead() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    let mut actions = rig.at(8_000, MachineEvent::GoAway(s(1), Duration::from_secs(50)));
    actions.extend(rig.tick_to(8_500));
    assert!(has(&actions, Action::Close(s(1))), "{actions:?}");
    assert!(!actions.iter().any(|a| matches!(
        a,
        Action::Open(_) | Action::RequestRenewalSlot | Action::ReportError(_)
    )));
    assert!(!sends(&actions));
    rig.closed(s(1));
    assert_eq!(rig.state(), SessionState::Dormant);
    assert!(rig.machine.is_paused());
    rig.at(9_000, MachineEvent::Resume);
    let actions = rig.at(9_100, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(2))));
}

#[test]
fn a_configuration_change_during_the_pause_closes_the_session() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    let actions = rig.config_changed();
    assert!(has(&actions, Action::Close(s(1))), "{actions:?}");
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
    assert!(rig.machine.is_paused());
}

#[test]
fn a_renewal_during_the_pause_waits_for_the_cut_phrase() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::Pause);
    let actions = rig.at(1_100, MachineEvent::GoAway(s(1), Duration::from_secs(50)));
    assert!(!has(&actions, Action::Close(s(1))));
    let first = Policy::default().first_audio_wait.as_millis() as u64;
    let before = rig.tick_to(1_000 + first - 100);
    assert!(!has(&before, Action::Close(s(1))));
    let after = rig.tick_to(1_000 + first + 100);
    assert!(has(&after, Action::Close(s(1))));
    assert!(!after.iter().any(|a| matches!(a, Action::Open(_))));
}
