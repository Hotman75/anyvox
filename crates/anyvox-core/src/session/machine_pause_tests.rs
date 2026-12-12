//! Switches to the replacement made in a pause: B gets no speech tail, and
//! A's drain counts from the end of its last stream, however the direction
//! came back to it.

use super::*;

/// Speaking on S1, then a pause: S2 ready, the switch made 300 ms into the
/// pause, at `pause + 300`.
fn switched_in_a_pause(pause: u64) -> (Rig, Vec<Action>) {
    let mut rig = Rig::streaming();
    rig.now = 1_000;
    rig.tick_to(55 * MIN);
    rig.send(MachineEvent::RenewalSlotGranted);
    rig.tick_to(55 * MIN + 300);
    rig.send(MachineEvent::SessionReady(s(2)));
    rig.at(pause, MachineEvent::SpeechEnded);
    rig.tick_to(pause + 200);
    let actions = rig.tick_to(pause + 300);
    (rig, actions)
}

/// The end of A's stream is the end of the phrase: the tail of the pause
/// is sent to no one, and B's stream is not ended at the tail's end
/// without having started.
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
    let actions = rig.tick_to(pause + 2_500);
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
/// translation is not held back 3 s more.
#[test]
fn drain_after_switching_back_on_counts_from_the_last_stream() {
    let mut rig = Rig::streaming();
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
    let actions = rig.tick_to(switch + 300);
    assert!(
        has(&actions, Action::Close(s(1))),
        "A held open after its last stream ended long ago: {actions:?}"
    );
}
