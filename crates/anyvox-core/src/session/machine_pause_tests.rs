//! Switches to the replacement made in a pause: A keeps its whole tail, B
//! gets none of it, and A's drain counts from the end of its last stream,
//! however the direction came back to it.

use super::*;

/// Speaking on S1 (answered), then a pause: S2 ready, the switch made once
/// A's tail is over, at `pause + 2_000`.
fn switched_in_a_pause(pause: u64) -> (Rig, Vec<Action>) {
    let mut rig = Rig::streaming();
    rig.now = 1_000;
    rig.tick_to(55 * MIN);
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.tick_to(55 * MIN + 300);
    rig.send(MachineEvent::SessionReady(s(2)));
    rig.at(pause - 500, MachineEvent::AudibleOutput(s(1)));
    rig.at(pause, MachineEvent::SpeechEnded);
    let held = rig.tick_to(pause + 1_900);
    assert!(held.is_empty(), "A's tail is not cut: {held:?}");
    let actions = rig.tick_to(pause + 2_000);
    (rig, actions)
}

/// The end of A's stream is the end of the phrase: the tail went to A,
/// none of it is sent to B, and B's stream is not ended without having
/// started.
#[test]
fn switch_in_a_pause_sends_the_tail_to_no_one() {
    let pause = 55 * MIN + 5_000;
    let (mut rig, actions) = switched_in_a_pause(pause);
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    assert_eq!(
        rig.machine.route(),
        SendRoute::Discard,
        "tail not sent to B"
    );
    assert_eq!(
        rig.state(),
        SessionState::Idle,
        "A drains, B waits for speech"
    );
    let actions = rig.tick_to(pause + 8_000);
    assert!(
        !has(&actions, Action::EndAudioStream(s(2))),
        "B's stream ended without starting: {actions:?}"
    );
    let actions = rig.send(MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Route(SendRoute::Send(s(2)))));
    assert_eq!(rig.state(), SessionState::Streaming);
}

/// Switched off and back on after the phrase, without speaking: a
/// language change then replaces S1 in a pause, and A's drain counts from
/// the end of its last stream, not from switching back on, so B's
/// translation is held back only for A's quiet once B is heard (500 ms),
/// not `drain_wait` (3 s) after switching back on.
#[test]
fn drain_after_switching_back_on_counts_from_the_last_stream() {
    let mut rig = Rig::streaming();
    rig.at(500, MachineEvent::AudibleOutput(s(1)));
    rig.at(1_000, MachineEvent::SpeechEnded);
    let actions = rig.tick_to(3_000);
    assert!(has(&actions, Action::EndAudioStream(s(1))), "phrase ended");
    rig.at(4_000, MachineEvent::Disable);
    assert_eq!(rig.state(), SessionState::Warm);
    rig.at(10_000, MachineEvent::Enable);
    assert_eq!(rig.state(), SessionState::Idle);
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let switch = rig.now + 100;
    let actions = rig.at(switch, MachineEvent::SessionReady(s(2)));
    assert!(
        has(
            &actions,
            Action::Play(PlayRoute {
                current: Some(s(1)),
                next: Some(s(2))
            })
        ),
        "switched: {actions:?}"
    );
    rig.at(switch + 100, MachineEvent::AudibleOutput(s(2)));
    let actions = rig.tick_to(switch + 1_400);
    assert!(
        !has(&actions, Action::Close(s(1))),
        "A's quiet: {actions:?}"
    );
    assert!(
        !has(&actions, Action::EndAudioStream(s(1))),
        "A's stream had already ended: {actions:?}"
    );
    let actions = rig.tick_to(switch + 1_500);
    assert!(
        has(&actions, Action::Close(s(1))),
        "A held open after its last stream ended long ago: {actions:?}"
    );
}
