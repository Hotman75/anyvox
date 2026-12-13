//! Switching on and off, opening a main session, held audio and its flush,
//! and the back-off after failed connections.

use super::*;

#[test]
fn off_enable_disable() {
    let mut rig = Rig::new();
    assert_eq!(rig.state(), SessionState::Off);
    assert_eq!(rig.machine.output(), OutputRoute::Original);
    let actions = rig.send(MachineEvent::Enable);
    assert_eq!(rig.state(), SessionState::Dormant);
    assert_eq!(actions, [Action::Output(OutputRoute::Silence)]);
    let actions = rig.send(MachineEvent::Disable);
    assert_eq!(rig.state(), SessionState::Off);
    assert_eq!(actions, [Action::Output(OutputRoute::Original)]);
    for event in [
        MachineEvent::SpeechStarted,
        MachineEvent::Tick,
        MachineEvent::Unblock,
        MachineEvent::ConfigChanged,
    ] {
        assert!(rig.send(event).is_empty(), "{event:?}");
        assert_eq!(rig.state(), SessionState::Off);
    }
}

#[test]
fn enabling_while_speaking_connects_at_once() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.send(MachineEvent::Enable);
    assert!(has(&actions, Action::Open(s(1))));
    assert_eq!(rig.state(), SessionState::Connecting);
}

#[test]
fn speech_in_dormant_opens_and_holds_audio() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    let actions = rig.send(MachineEvent::SpeechStarted);
    assert_eq!(
        actions,
        [Action::Open(s(1)), Action::Route(SendRoute::Hold)]
    );
    assert_eq!(rig.state(), SessionState::Connecting);
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
}

#[test]
fn ready_sends_held_audio_and_plays_the_translation() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.at(250, MachineEvent::SessionReady(s(1)));
    assert_eq!(
        actions,
        [
            Action::Route(SendRoute::Send(s(1))),
            Action::Play(PlayRoute {
                current: Some(s(1)),
                next: None
            }),
            Action::Output(OutputRoute::Translation),
        ]
    );
    assert_eq!(rig.state(), SessionState::Streaming);
}

#[test]
fn ready_after_speech_is_over_sends_held_audio_then_ends_the_stream() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    rig.at(500, MachineEvent::SpeechEnded);
    let actions = rig.at(2_600, MachineEvent::SessionReady(s(1)));
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
    assert!(
        !has(&actions, Action::EndAudioStream(s(1))),
        "held audio not sent yet"
    );
    assert_eq!(rig.state(), SessionState::Streaming);
    assert!(rig.tick_to(3_000).is_empty(), "still flushing");
    // Sent in a burst, the held phrase is translated only while the session
    // keeps receiving (unconfirmed hypothesis): the tail counts from the
    // end of the flush, and waits for the phrase's first answer.
    assert!(rig.send(MachineEvent::HeldAudioSent).is_empty());
    assert!(rig.tick_to(6_100).is_empty(), "tail after the flush");
    let actions = rig.tick_to(6_200);
    assert_eq!(
        actions,
        [
            Action::EndAudioStream(s(1)),
            Action::Route(SendRoute::Discard)
        ]
    );
    assert_eq!(rig.state(), SessionState::Idle);
}

#[test]
fn held_audio_never_confirmed_ends_the_stream_after_the_flush_limit() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    rig.at(500, MachineEvent::SpeechEnded);
    rig.at(2_600, MachineEvent::SessionReady(s(1)));
    // The flush gives up at 5.6 s; the tail counts from there, waiting
    // `first_audio_wait` for an answer that never comes.
    assert!(rig.tick_to(8_700).is_empty());
    let actions = rig.tick_to(8_800);
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    assert_eq!(rig.state(), SessionState::Idle);
}

#[test]
fn the_flush_is_awaited_only_until_the_held_audio_is_sent() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    assert!(!rig.machine.awaits_held_audio(), "connecting");
    rig.at(250, MachineEvent::SessionReady(s(1)));
    assert!(rig.machine.awaits_held_audio());
    rig.at(300, MachineEvent::HeldAudioSent);
    assert!(!rig.machine.awaits_held_audio());

    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    rig.at(250, MachineEvent::SessionReady(s(1)));
    rig.tick_to(3_250);
    assert!(!rig.machine.awaits_held_audio(), "gave up at `flush_max`");
}

#[test]
fn held_audio_sent_while_speaking_changes_nothing() {
    let mut rig = Rig::streaming();
    assert!(rig.send(MachineEvent::HeldAudioSent).is_empty());
    rig.at(500, MachineEvent::AudibleOutput(s(1)));
    rig.at(1_000, MachineEvent::SpeechEnded);
    assert!(rig.tick_to(2_900).is_empty());
    assert!(has(&rig.tick_to(3_000), Action::EndAudioStream(s(1))));
}

#[test]
fn connecting_plays_silence_then_the_original_voice() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    assert!(rig.tick_to(2_900).is_empty());
    let actions = rig.tick_to(3_000);
    assert_eq!(actions, [Action::Output(OutputRoute::Original)]);
}

#[test]
fn connection_failures_back_off_doubling_up_to_thirty_seconds() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let mut session = 1;
    let mut waits = Vec::new();
    for _ in 0..9 {
        let actions = rig.send(MachineEvent::SessionClosed(
            s(session),
            CloseReason::Network,
        ));
        assert!(has(&actions, Action::ReportError(ErrorCode::Network)));
        assert_eq!(rig.state(), SessionState::Backoff);
        assert_eq!(rig.machine.route(), SendRoute::Hold, "pre-roll kept");
        let failed_at = rig.now;
        loop {
            rig.now += 100;
            let actions = rig.send(MachineEvent::Tick);
            if actions.iter().any(|a| matches!(a, Action::Open(_))) {
                break;
            }
        }
        waits.push(rig.now - failed_at);
        session += 1;
        assert_eq!(rig.state(), SessionState::Connecting);
    }
    assert_eq!(
        waits,
        [
            500, 1_000, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000, 30_000
        ]
    );
    rig.send(MachineEvent::SessionReady(s(session)));
    rig.send(MachineEvent::SessionClosed(
        s(session),
        CloseReason::Network,
    ));
    let failed_at = rig.now;
    rig.tick_to(failed_at + 500);
    assert_eq!(
        rig.state(),
        SessionState::Connecting,
        "counter reset by Ready"
    );
}

#[test]
fn connection_timeout_counts_as_network_failure() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.tick_to(10_000);
    assert!(has(&actions, Action::Close(s(1))));
    assert!(has(&actions, Action::ReportError(ErrorCode::Network)));
    assert_eq!(rig.state(), SessionState::Backoff);
}

#[test]
fn backoff_ends_in_dormant_when_nobody_speaks() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    rig.at(100, MachineEvent::SpeechEnded);
    // Fails once the two-second speech tail is over: nothing left to send.
    rig.at(
        2_500,
        MachineEvent::SessionClosed(s(1), CloseReason::Network),
    );
    let actions = rig.tick_to(4_000);
    assert_eq!(rig.state(), SessionState::Dormant);
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
    assert!(has(&actions, Action::Route(SendRoute::Discard)));
}
