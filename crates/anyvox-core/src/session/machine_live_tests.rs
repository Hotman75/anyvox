//! A live session: end of the speech tail, idle and warm sessions,
//! configuration changes, closures of the main session and unknown events.

use super::*;

#[test]
fn end_of_speech_tail_goes_idle_then_closes_after_ninety_seconds() {
    let mut rig = Rig::streaming();
    // The phrase was answered and the translation is quiet.
    rig.at(500, MachineEvent::AudibleOutput(s(1)));
    rig.at(1_000, MachineEvent::SpeechEnded);
    assert!(rig.tick_to(2_900).is_empty());
    let actions = rig.tick_to(3_000);
    assert_eq!(
        actions,
        [
            Action::EndAudioStream(s(1)),
            Action::Route(SendRoute::Discard)
        ]
    );
    assert_eq!(rig.state(), SessionState::Idle);
    assert_eq!(rig.machine.output(), OutputRoute::Translation);
    assert!(rig.tick_to(92_900).is_empty());
    let actions = rig.tick_to(93_000);
    assert!(has(&actions, Action::Close(s(1))));
    assert_eq!(rig.state(), SessionState::Dormant);
}

/// Translated sound still coming at the end of the 2 s tail keeps
/// the stream open; it ends once the sound has stopped for `tail_quiet`.
#[test]
fn tail_stretches_while_the_translation_has_sound() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    for ms in (1_100..=3_850).step_by(250) {
        rig.tick_to(ms);
        assert!(
            rig.send(MachineEvent::AudibleOutput(s(1))).is_empty(),
            "still translating at {ms} ms"
        );
    }
    assert_eq!(rig.state(), SessionState::Streaming);
    assert!(rig.tick_to(4_500).is_empty(), "quiet for less than 750 ms");
    let actions = rig.tick_to(4_600);
    assert_eq!(
        actions,
        [
            Action::EndAudioStream(s(1)),
            Action::Route(SendRoute::Discard)
        ]
    );
    assert_eq!(rig.state(), SessionState::Idle);
}

/// Sound from another session (A draining) does not stretch the tail of
/// the main session, and endless sound stops at `tail_max`.
#[test]
fn tail_ends_at_the_limit_whatever_the_sound() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    rig.tick_to(4_100);
    rig.send(MachineEvent::AudibleOutput(s(9)));
    assert!(has(&rig.tick_to(4_200), Action::EndAudioStream(s(1))));

    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    let mut ended = None;
    while rig.now < 8_000 && ended.is_none() {
        let actions = rig.tick_to(rig.now + 100);
        if has(&actions, Action::EndAudioStream(s(1))) {
            ended = Some(rig.now);
        }
        rig.send(MachineEvent::AudibleOutput(s(1)));
    }
    assert_eq!(ended, Some(7_000), "6 s after the end of speech");
}

#[test]
fn speech_resuming_during_the_tail_keeps_streaming() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    rig.tick_to(2_500);
    rig.send(MachineEvent::SpeechStarted);
    assert!(rig.tick_to(10_000).is_empty());
    assert_eq!(rig.state(), SessionState::Streaming);
}

#[test]
fn speech_in_idle_streams_again_on_the_same_session() {
    let mut rig = Rig::streaming();
    rig.at(0, MachineEvent::SpeechEnded);
    rig.tick_to(5_000);
    let actions = rig.send(MachineEvent::SpeechStarted);
    assert_eq!(actions, [Action::Route(SendRoute::Send(s(1)))]);
    assert_eq!(rig.state(), SessionState::Streaming);
}

#[test]
fn switching_off_keeps_the_session_warm() {
    let mut rig = Rig::streaming();
    let actions = rig.at(1_000, MachineEvent::Disable);
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    assert!(has(&actions, Action::Output(OutputRoute::Original)));
    assert!(has(&actions, Action::Route(SendRoute::Discard)));
    assert_eq!(rig.state(), SessionState::Warm);

    let actions = rig.at(5_000, MachineEvent::Enable);
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
    assert_eq!(rig.machine.output(), OutputRoute::Translation);
    assert_eq!(rig.state(), SessionState::Streaming, "still speaking");

    rig.send(MachineEvent::Disable);
    rig.send(MachineEvent::SpeechStarted);
    assert_eq!(
        rig.machine.route(),
        SendRoute::Discard,
        "nothing sent in Warm"
    );
    assert!(rig.tick_to(94_900).is_empty());
    let actions = rig.tick_to(95_000);
    assert_eq!(actions, [Action::Close(s(1))]);
    assert_eq!(rig.state(), SessionState::Off);
}

#[test]
fn warm_session_closed_or_reconfigured_ends_in_off() {
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Disable);
    rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Network));
    assert_eq!(rig.state(), SessionState::Off);

    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Disable);
    let actions = rig.config_changed();
    assert!(has(&actions, Action::Close(s(1))));
    assert_eq!(rig.state(), SessionState::Off);
}

#[test]
fn configuration_change_while_connecting_reopens() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.config_changed();
    assert_eq!(actions, [Action::Close(s(1)), Action::RequestRenewalSlot]);
    assert_eq!(rig.state(), SessionState::Connecting);
    assert_eq!(rig.machine.route(), SendRoute::Hold);
    let actions = rig.closed(s(1));
    assert_eq!(actions, [Action::Open(s(2)), Action::ReleaseRenewalSlot]);
    assert_eq!(rig.machine.route(), SendRoute::Hold);

    // With the shared slot, the new session does not wait for the old one.
    rig.config_changed();
    let actions = rig.send(MachineEvent::RenewalSlotGranted);
    assert_eq!(actions, [Action::Open(s(3))]);
    let actions = rig.closed(s(2));
    assert_eq!(actions, [Action::ReleaseRenewalSlot]);
}

#[test]
fn a_burst_of_configuration_changes_reopens_once() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    for ms in (0..1_000).step_by(100) {
        assert!(rig.at(ms, MachineEvent::ConfigChanged).is_empty());
    }
    assert!(rig.tick_to(900 + DEBOUNCE - 100).is_empty());
    let actions = rig.tick_to(900 + DEBOUNCE);
    assert!(has(&actions, Action::Close(s(1))));
    rig.closed(s(1));
    assert_eq!(rig.machine.sessions_in_use(), 1);
    let rest = rig.tick_to(5_000);
    assert!(
        !rest
            .iter()
            .any(|a| matches!(a, Action::Open(_) | Action::Close(_))),
        "a single reopening: {rest:?}"
    );
}

#[test]
fn a_change_pending_when_a_session_opens_is_not_applied_twice() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::ConfigChanged);
    rig.at(100, MachineEvent::SpeechStarted);
    let actions = rig.tick_to(2_000);
    assert!(actions.is_empty(), "{actions:?}");
}

#[test]
fn main_session_closures() {
    // Expected closure while idle: wait for speech.
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::SpeechEnded);
    rig.tick_to(3_000);
    rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Inactivity));
    assert_eq!(rig.state(), SessionState::Dormant);

    // Expected closure while speaking: reopen at once.
    let mut rig = Rig::streaming();
    let actions = rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Deadline));
    assert!(has(&actions, Action::Open(s(2))));
    assert_eq!(rig.state(), SessionState::Connecting);
    assert!(!actions.iter().any(|a| matches!(a, Action::ReportError(_))));

    // Network loss: back off.
    let mut rig = Rig::streaming();
    let actions = rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Network));
    assert!(has(&actions, Action::ReportError(ErrorCode::Network)));
    assert_eq!(rig.state(), SessionState::Backoff);

    // Key revoked: block.
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::SessionClosed(s(1), CloseReason::KeyRejected));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::KeyRejected));
}

#[test]
fn events_about_unknown_sessions_are_ignored() {
    let mut rig = Rig::streaming();
    for event in [
        MachineEvent::SessionReady(s(7)),
        MachineEvent::SessionClosed(s(7), CloseReason::Network),
        MachineEvent::GoAway(s(7), Duration::from_secs(1)),
        MachineEvent::AudibleOutput(s(7)),
    ] {
        assert!(rig.send(event).is_empty(), "{event:?}");
    }
    assert_eq!(rig.state(), SessionState::Streaming);
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    assert!(rig.send(MachineEvent::SessionReady(s(9))).is_empty());
    assert_eq!(rig.state(), SessionState::Connecting);
}
