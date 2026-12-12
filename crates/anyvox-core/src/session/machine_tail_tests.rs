//! The adaptive tail against the rest of the machine: speech resuming
//! during its extension, short phrases answered late, and renewals or a
//! lost main session while it runs.

use super::*;

/// Sends translated sound from `session` every 250 ms from `from` to `to`
/// included, asserting that nothing happens meanwhile.
fn sound_until(rig: &mut Rig, session: SessionId, from: u64, to: u64) {
    for ms in (from..=to).step_by(250) {
        let actions = rig.tick_to(ms);
        assert!(actions.is_empty(), "at {ms} ms: {actions:?}");
        rig.send(MachineEvent::AudibleOutput(session));
    }
}

/// Speech resuming after more than `speech_tail`, while the tail is only
/// stretched by sound still coming, keeps the same stream; the next phrase
/// then has its own tail.
#[test]
fn speech_resuming_during_the_adaptive_extension_keeps_streaming() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    sound_until(&mut rig, s(1), 1_250, 3_500);
    rig.at(3_600, MachineEvent::SpeechStarted);
    assert!(rig.tick_to(10_000).is_empty());
    assert_eq!(rig.state(), SessionState::Streaming);

    // The new phrase is not answered yet: `first_audio_wait` after its end.
    rig.at(10_000, MachineEvent::SpeechEnded);
    assert!(rig.tick_to(13_100).is_empty());
    assert!(has(&rig.tick_to(13_200), Action::EndAudioStream(s(1))));
}

/// "Yes": 400 ms of speech, answered 2.7 s later. Quiet after `speech_tail`
/// proves nothing yet: the stream stays open until the answer has come and
/// fallen quiet.
#[test]
fn a_short_phrase_answered_late_is_not_cut() {
    let mut rig = Rig::streaming();
    rig.at(400, MachineEvent::SpeechEnded);
    assert!(rig.tick_to(3_100).is_empty(), "first answer still awaited");
    rig.send(MachineEvent::AudibleOutput(s(1)));
    rig.at(3_350, MachineEvent::AudibleOutput(s(1)));
    assert!(rig.tick_to(4_000).is_empty());
    assert!(has(&rig.tick_to(4_100), Action::EndAudioStream(s(1))));
}

/// A replacement ready during speech does not take over in the pause while
/// A's tail still carries the end of the sentence: it switches once the
/// tail is over, and B gets none of it.
#[test]
fn a_renewal_waits_for_the_tail_before_switching_in_a_pause() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::GoAway(s(1), Duration::from_secs(300)));
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(1_200, MachineEvent::SessionReady(s(2)));
    assert_eq!(rig.state(), SessionState::Renewing);
    rig.at(2_000, MachineEvent::SpeechEnded);
    sound_until(&mut rig, s(1), 2_250, 5_500);
    assert_eq!(rig.machine.route(), SendRoute::Send(s(1)), "A's tail");
    assert!(rig.tick_to(6_200).is_empty(), "A still quiet for < 750 ms");
    let actions = rig.tick_to(6_300);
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
    assert_eq!(rig.state(), SessionState::Idle, "B waits for speech");
}

/// The main session lost during its tail, with B ready: B is promoted, but
/// the rest of A's tail is not sent (nor billed) to it; B starts with the
/// next speech.
#[test]
fn main_lost_during_the_tail_promotes_b_without_the_tail() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::GoAway(s(1), Duration::from_secs(300)));
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(1_200, MachineEvent::SessionReady(s(2)));
    rig.at(2_000, MachineEvent::SpeechEnded);
    rig.tick_to(3_000);
    assert_eq!(rig.machine.route(), SendRoute::Send(s(1)), "A's tail");
    let actions = rig.send(MachineEvent::SessionClosed(s(1), CloseReason::Deadline));
    assert!(
        has(&actions, Action::Route(SendRoute::Discard)),
        "{actions:?}"
    );
    assert!(!has(&actions, Action::Route(SendRoute::Send(s(2)))));
    assert_eq!(rig.state(), SessionState::Idle);
    let actions = rig.tick_to(20_000);
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::EndAudioStream(_) | Action::Route(_))),
        "B's stream neither started nor ended: {actions:?}"
    );
    let actions = rig.at(20_000, MachineEvent::SpeechStarted);
    assert_eq!(actions, [Action::Route(SendRoute::Send(s(2)))]);
}

/// The main session lost during speech: B carries on at once.
#[test]
fn main_lost_during_speech_sends_to_b_at_once() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::GoAway(s(1), Duration::from_secs(300)));
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(1_200, MachineEvent::SessionReady(s(2)));
    let actions = rig.at(
        1_500,
        MachineEvent::SessionClosed(s(1), CloseReason::Deadline),
    );
    assert!(has(&actions, Action::Route(SendRoute::Send(s(2)))));
    assert_eq!(rig.state(), SessionState::Streaming);
}
