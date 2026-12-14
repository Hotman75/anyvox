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
    assert!(rig.tick_to(13_900).is_empty());
    assert!(has(&rig.tick_to(14_000), Action::EndAudioStream(s(1))));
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
    assert!(rig.tick_to(5_300).is_empty());
    assert!(has(&rig.tick_to(5_350), Action::EndAudioStream(s(1))));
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
    assert!(rig.tick_to(7_400).is_empty(), "A still quiet for < 2 s");
    let actions = rig.tick_to(7_500);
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

/// Phrase 2 (400 ms), said within phrase 1's tail while phrase 1's late
/// translation is still playing: that sound is not taken for phrase 2's
/// answer, so phrase 2's stream waits for its own translation, which comes
/// 2.7 s after it and is played.
#[test]
fn a_short_phrase_in_the_previous_tail_gets_its_own_translation() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    sound_until(&mut rig, s(1), 1_250, 1_750);
    assert!(rig.at(2_000, MachineEvent::SpeechStarted).is_empty());
    sound_until(&mut rig, s(1), 2_000, 2_250);
    rig.at(2_400, MachineEvent::SpeechEnded);
    // Phrase 1's translation goes on after phrase 2.
    sound_until(&mut rig, s(1), 2_500, 3_000);
    // Phrase 2's own translation, after 2 s of quiet.
    sound_until(&mut rig, s(1), 5_100, 5_600);
    assert!(
        rig.tick_to(7_500).is_empty(),
        "phrase 2's answer still heard"
    );
    assert!(has(&rig.tick_to(7_600), Action::EndAudioStream(s(1))));
}

/// B lost while A drains: A is not closed with it, it finishes its
/// translation (fed silence meanwhile), then its stream ends and it closes.
#[test]
fn a_drain_outlives_the_loss_of_its_successor() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    assert_eq!(rig.machine.drain_feed(), Some(s(1)), "A drains");
    let actions = rig.at(600, MachineEvent::SessionClosed(s(2), CloseReason::Network));
    assert!(!has(&actions, Action::Close(s(1))), "{actions:?}");
    assert_eq!(rig.machine.drain_feed(), Some(s(1)), "A still drains");
    // Waiting for a new session, A's translation is still played.
    assert_ne!(rig.state(), SessionState::Streaming);
    assert_eq!(
        rig.machine.play(),
        PlayRoute {
            current: Some(s(1)),
            next: None
        }
    );
    assert_eq!(rig.machine.output(), OutputRoute::Translation);
    rig.at(1_000, MachineEvent::AudibleOutput(s(1)));
    // B never heard: A is kept `drain_wait` (3 s) after its last sound.
    let actions = rig.tick_to(3_900);
    assert!(!has(&actions, Action::Close(s(1))), "{actions:?}");
    assert!(!has(&actions, Action::EndAudioStream(s(1))), "{actions:?}");
    let actions = rig.tick_to(4_000);
    assert!(has(&actions, Action::EndAudioStream(s(1))), "{actions:?}");
    assert!(has(&actions, Action::Close(s(1))), "{actions:?}");
    assert_eq!(rig.machine.drain_feed(), None);
    assert_eq!(rig.machine.play(), PlayRoute::default());
}

/// B lost after it was heard: A's quiet is no longer shortened for it.
#[test]
fn an_orphan_drain_forgets_its_lost_successor() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    rig.at(600, MachineEvent::AudibleOutput(s(2)));
    rig.at(700, MachineEvent::SessionClosed(s(2), CloseReason::Network));
    rig.at(1_000, MachineEvent::AudibleOutput(s(1)));
    let actions = rig.tick_to(3_900);
    assert!(!has(&actions, Action::Close(s(1))), "{actions:?}");
    assert!(has(&rig.tick_to(4_000), Action::Close(s(1))));
}

/// Switched off while an orphan drains: nothing it says is played, it is
/// closed at once and fed no more.
#[test]
fn an_orphan_drain_is_closed_when_switched_off() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    rig.at(600, MachineEvent::SessionClosed(s(2), CloseReason::Network));
    let actions = rig.at(700, MachineEvent::Disable);
    assert!(has(&actions, Action::Close(s(1))), "{actions:?}");
    assert_eq!(rig.machine.drain_feed(), None);
    assert_eq!(rig.machine.play(), PlayRoute::default());
}

/// The orphan counts toward the direction's sessions: a new main session
/// opens beside it only with the shared slot, kept until the orphan ends.
#[test]
fn an_orphan_drain_takes_room_from_a_new_session() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    // B ends on its own (not a network failure): speech wants a session.
    let actions = rig.at(
        600,
        MachineEvent::SessionClosed(s(2), CloseReason::Deadline),
    );
    assert!(has(&actions, Action::Open(s(3))), "slot held: {actions:?}");
    assert!(!has(&actions, Action::ReleaseRenewalSlot), "{actions:?}");
    assert_eq!(rig.machine.sessions_in_use(), 2, "the orphan and S3");
}

/// After a network loss the slot is given back; once the back-off is over,
/// the new main session waits for the slot while the orphan drains.
#[test]
fn a_new_session_waits_for_the_slot_while_an_orphan_drains() {
    let mut rig = Rig::streaming();
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.at(500, MachineEvent::SessionReady(s(2)));
    let actions = rig.at(600, MachineEvent::SessionClosed(s(2), CloseReason::Network));
    assert!(has(&actions, Action::ReleaseRenewalSlot), "{actions:?}");
    let actions = rig.tick_to(1_200);
    assert!(!has(&actions, Action::Open(s(3))), "{actions:?}");
    assert!(has(&actions, Action::RequestRenewalSlot), "{actions:?}");
    let actions = rig.send(MachineEvent::RenewalSlotGranted);
    assert!(has(&actions, Action::Open(s(3))), "{actions:?}");
}
