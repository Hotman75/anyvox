//! Renewal of a live session: the shared slot, the replacement, the switch
//! to it, the drain of the replaced session and their failures.

use super::*;

#[test]
fn spurious_slot_grant_is_given_back() {
    let mut rig = Rig::streaming();
    assert_eq!(
        rig.send(MachineEvent::RenewalSlotGranted),
        [Action::ReleaseRenewalSlot]
    );
}

/// Renewal at 55 min: B opens with the slot, takes over on a 300 ms pause,
/// A drains then closes and the slot is given back.
#[test]
fn renewal_by_age_switches_on_a_pause() {
    let mut rig = Rig::streaming();
    assert!(rig.tick_to(55 * MIN - 100).is_empty());
    let actions = rig.tick_to(55 * MIN);
    assert_eq!(actions, [Action::RequestRenewalSlot]);
    assert_eq!(
        rig.state(),
        SessionState::Streaming,
        "no B without the slot"
    );

    let actions = rig.send(MachineEvent::RenewalSlotGranted);
    assert_eq!(actions, [Action::Open(s(2))]);
    assert_eq!(rig.state(), SessionState::Renewing);
    rig.tick_to(55 * MIN + 300);
    assert!(
        rig.send(MachineEvent::SessionReady(s(2))).is_empty(),
        "speaking"
    );
    assert_eq!(
        rig.machine.route(),
        SendRoute::Send(s(1)),
        "A still carries audio"
    );

    let pause = 55 * MIN + 5_000;
    rig.at(pause - 500, MachineEvent::AudibleOutput(s(1)));
    rig.at(pause, MachineEvent::SpeechEnded);
    // A's tail is not cut by the switch: it waits for the tail to end.
    assert!(rig.tick_to(pause + 1_900).is_empty());
    let actions = rig.tick_to(pause + 2_000);
    assert_eq!(
        actions,
        [
            Action::EndAudioStream(s(1)),
            Action::Route(SendRoute::Discard),
            Action::Play(PlayRoute {
                current: Some(s(1)),
                next: Some(s(2))
            }),
        ]
    );
    // The phrase ended with A's stream: B starts with the next speech.
    assert_eq!(rig.state(), SessionState::Idle);

    rig.at(pause + 2_100, MachineEvent::AudibleOutput(s(1)));
    // B has sound waiting: 300 ms of quiet from A end the drain, but, the
    // switch being made in a pause, not before 3 s after A's stream ended
    // (its last sentence may be late).
    rig.at(pause + 2_150, MachineEvent::AudibleOutput(s(2)));
    let actions = rig.tick_to(pause + 4_900);
    assert!(!has(&actions, Action::Close(s(1))), "A's end may be late");
    let actions = rig.tick_to(pause + 5_000);
    assert_eq!(
        actions,
        [
            Action::Close(s(1)),
            Action::Play(PlayRoute {
                current: Some(s(2)),
                next: None
            }),
        ]
    );
    assert_eq!(rig.machine.sessions_in_use(), 2, "A closing");
    assert_eq!(rig.closed(s(1)), [Action::ReleaseRenewalSlot]);
}

/// B never produces sound: A is closed `drain_wait` after its last sound
/// (or the switch), then B plays alone. Switched during speech here, so
/// only the quiet since A's last sound counts; meanwhile A is fed silence
/// and its stream ends only then.
#[test]
fn silent_successor_closes_a_after_the_drain_wait() {
    let mut rig = Rig::streaming();
    rig.now = 1_000;
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let switch = 2_000;
    let actions = rig.at(switch, MachineEvent::SessionReady(s(2)));
    assert!(!has(&actions, Action::EndAudioStream(s(1))), "A still fed");
    assert_eq!(rig.machine.drain_feed(), Some(s(1)));
    rig.at(switch + 500, MachineEvent::AudibleOutput(s(1)));
    assert!(rig.tick_to(switch + 3_400).is_empty());
    let actions = rig.tick_to(switch + 3_500);
    assert_eq!(
        actions,
        [
            Action::EndAudioStream(s(1)),
            Action::Close(s(1)),
            Action::Play(PlayRoute {
                current: Some(s(2)),
                next: None
            }),
        ]
    );
}

#[test]
fn go_away_renews_at_once_and_forces_the_switch_before_the_deadline() {
    let mut rig = Rig::streaming();
    let actions = rig.at(
        20 * MIN,
        MachineEvent::GoAway(s(1), Duration::from_secs(50)),
    );
    assert_eq!(actions, [Action::RequestRenewalSlot]);
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.send(MachineEvent::SessionReady(s(2)));
    let deadline = 20 * MIN + 50_000;
    assert!(
        rig.tick_to(deadline - 10_100).is_empty(),
        "speaking, no pause"
    );
    let actions = rig.tick_to(deadline - 10_000);
    assert!(!has(&actions, Action::EndAudioStream(s(1))), "A still fed");
    assert_eq!(rig.machine.drain_feed(), Some(s(1)));
    assert!(has(&actions, Action::Route(SendRoute::Send(s(2)))));
}

#[test]
fn configuration_change_switches_as_soon_as_b_is_ready() {
    let mut rig = Rig::streaming();
    rig.now = 1_000;
    let actions = rig.config_changed();
    assert_eq!(actions, [Action::RequestRenewalSlot]);
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.at(1_700, MachineEvent::SessionReady(s(2)));
    assert!(!has(&actions, Action::EndAudioStream(s(1))), "A still fed");
    assert_eq!(rig.machine.drain_feed(), Some(s(1)));
    assert!(has(&actions, Action::Route(SendRoute::Send(s(2)))));
}

#[test]
fn configuration_change_during_a_renewal_reopens_b() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.config_changed();
    assert_eq!(actions, [Action::Close(s(2))]);
    assert_eq!(rig.machine.sessions_in_use(), 2, "B closing");
    let actions = rig.closed(s(2));
    assert_eq!(actions, [Action::Open(s(3))]);
    assert_eq!(rig.state(), SessionState::Renewing);
}

#[test]
fn configuration_change_during_a_drain_waits_for_it() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    rig.at(520, MachineEvent::AudibleOutput(s(2)));
    let actions = rig.at(550, MachineEvent::ConfigChanged);
    assert!(actions.is_empty(), "{actions:?}");
    // B heard: A drains for 1.5 s of quiet after the switch.
    let actions = rig.tick_to(1_900);
    assert!(actions.is_empty(), "{actions:?}");
    let actions = rig.tick_to(2_000);
    assert!(has(&actions, Action::Close(s(1))));
    assert!(!has(&actions, Action::Open(s(3))), "A still closing");
    let actions = rig.tick_to(2_200);
    assert!(actions.is_empty(), "{actions:?}");
    let actions = rig.closed(s(1));
    assert!(
        has(&actions, Action::Open(s(3))),
        "slot kept for the next renewal"
    );
    assert!(!has(&actions, Action::ReleaseRenewalSlot));
}

#[test]
fn failed_replacement_is_retried_after_a_wait_without_the_slot() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.at(600, MachineEvent::SessionClosed(s(2), CloseReason::Network));
    assert_eq!(actions, [Action::ReleaseRenewalSlot]);
    assert_eq!(rig.state(), SessionState::Streaming);
    assert!(rig.tick_to(1_000).is_empty());
    let actions = rig.tick_to(1_100);
    assert_eq!(actions, [Action::RequestRenewalSlot]);
}

#[test]
fn replacement_that_never_gets_ready_times_out() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.tick_to(10_400);
    assert!(has(&actions, Action::Close(s(2))));
    assert!(
        !has(&actions, Action::ReleaseRenewalSlot),
        "B still closing"
    );
    assert_eq!(rig.closed(s(2)), [Action::ReleaseRenewalSlot]);
}

#[test]
fn replacement_blocked_by_quota_blocks_the_direction() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.send(MachineEvent::SessionClosed(s(2), CloseReason::Quota));
    assert!(has(&actions, Action::Close(s(1))));
    assert!(has(&actions, Action::ReleaseRenewalSlot));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
}

#[test]
fn main_lost_during_renewal_promotes_or_waits_for_b() {
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::GoAway(s(1), Duration::from_secs(50)));
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.send(MachineEvent::SessionReady(s(2)));
    let actions = rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Deadline));
    assert!(has(&actions, Action::Route(SendRoute::Send(s(2)))));
    assert!(has(&actions, Action::ReleaseRenewalSlot));
    assert_eq!(rig.state(), SessionState::Streaming);

    let mut rig = Rig::streaming();
    rig.send(MachineEvent::GoAway(s(1), Duration::from_secs(50)));
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Deadline));
    assert!(has(&actions, Action::Route(SendRoute::Hold)));
    assert!(has(&actions, Action::ReleaseRenewalSlot));
    assert_eq!(rig.state(), SessionState::Connecting);
    rig.send(MachineEvent::SessionReady(s(2)));
    assert_eq!(rig.machine.route(), SendRoute::Send(s(2)));
}

#[test]
fn switching_off_during_a_renewal_closes_b_and_gives_the_slot_back() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.send(MachineEvent::Disable);
    assert!(has(&actions, Action::Close(s(2))));
    assert!(
        !has(&actions, Action::ReleaseRenewalSlot),
        "B still closing"
    );
    assert_eq!(rig.state(), SessionState::Warm);
    assert_eq!(rig.closed(s(2)), [Action::ReleaseRenewalSlot]);
}

/// The service announces the end of the new main session while the
/// replaced one drains: the renewal is wished at once and opened as soon
/// as the drain is over.
#[test]
fn go_away_during_a_drain_renews_after_it() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    rig.at(600, MachineEvent::GoAway(s(2), Duration::from_secs(300)));
    let actions = rig.tick_to(3_400);
    assert!(!has(&actions, Action::Open(s(3))), "{actions:?}");
    let actions = rig.tick_to(3_500);
    assert!(
        has(&actions, Action::Close(s(1))),
        "drain over: {actions:?}"
    );
    let actions = rig.closed(s(1));
    assert!(has(&actions, Action::Open(s(3))), "{actions:?}");
}

/// The end of main announced during a long drain: the drain is cut short
/// once only the time to open and switch to a replacement is left before
/// `switch_margin`, and the replacement opens.
#[test]
fn go_away_on_main_cuts_a_long_drain_short() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    rig.at(600, MachineEvent::GoAway(s(2), Duration::from_secs(25)));
    // A keeps sounding: its drain would last until `drain_max`.
    let mut cut = None;
    for ms in (700..=6_000).step_by(100) {
        let actions = rig.at(ms, MachineEvent::AudibleOutput(s(1)));
        if cut.is_none() && has(&actions, Action::Close(s(1))) {
            cut = Some(ms);
        }
    }
    // 25.6 s - `switch_margin` (10 s) - `connect_timeout` (10 s).
    assert_eq!(cut, Some(5_600));
    let actions = rig.closed(s(1));
    assert!(has(&actions, Action::Open(s(3))), "{actions:?}");
}

/// The end announced while the session was kept warm: switched back on,
/// it is renewed at once rather than cut by the service.
#[test]
fn go_away_while_warm_renews_once_switched_back_on() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::Disable);
    rig.at(2_000, MachineEvent::GoAway(s(1), Duration::from_secs(60)));
    let actions = rig.at(3_000, MachineEvent::Enable);
    assert!(has(&actions, Action::RequestRenewalSlot), "{actions:?}");
    let actions = rig.send(MachineEvent::RenewalSlotGranted);
    assert!(has(&actions, Action::Open(s(2))), "{actions:?}");
}

/// The service announces the end of the session being drained: it is
/// closed `drain_deadline_margin` before that end.
#[test]
fn go_away_on_a_draining_session_shortens_its_drain() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    rig.at(600, MachineEvent::GoAway(s(1), Duration::from_secs(3)));
    let actions = rig.tick_to(1_500);
    assert!(!has(&actions, Action::Close(s(1))), "{actions:?}");
    assert!(has(&rig.tick_to(1_600), Action::Close(s(1))));
}
