//! Extreme policies: a timer set to "never" (`Duration::MAX`) is never
//! reached and overflows nothing.

use super::*;

/// Idle and warm sessions kept forever, a session that never ages: a whole
/// life of the machine runs without overflow, and nothing closes on time.
#[test]
fn timers_set_to_never_do_not_overflow() {
    let policy = Policy {
        idle_close: Duration::MAX,
        warm_close: Duration::MAX,
        renew_at_age: Duration::MAX,
        assumed_lifetime: Duration::MAX,
        ..Policy::default()
    };
    let mut rig = Rig::new();
    rig.machine = Machine::new(policy);
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    rig.send(MachineEvent::SessionReady(s(1)));
    rig.send(MachineEvent::HeldAudioSent);
    rig.at(1_000, MachineEvent::SpeechEnded);
    let actions = rig.tick_to(10 * MIN);
    assert!(!has(&actions, Action::Close(s(1))), "closed when idle");
    assert_eq!(rig.state(), SessionState::Idle);
    rig.send(MachineEvent::Disable);
    let actions = rig.tick_to(20 * MIN);
    assert!(!has(&actions, Action::Close(s(1))), "closed when warm");
    assert_eq!(rig.state(), SessionState::Warm);
}
