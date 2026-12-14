//! Continuous sending (the "listen" mode): a session as soon as translation
//! is on, no end of stream in the speaker's pauses, the stream ended only
//! after a long silence once the translation is quiet, and a switch that
//! feeds the replaced session silence instead of ending its stream.

use super::*;
use crate::pipeline::send_gating::SendGating;

/// Continuous sending, switched on at 0, S1 ready at 300 ms.
fn streaming() -> Rig {
    let mut rig = Rig::new();
    rig.machine.set_gating(SendGating::Continuous, at(0));
    let actions = rig.send(MachineEvent::Enable);
    assert!(has(&actions, Action::Open(s(1))), "{actions:?}");
    rig.at(300, MachineEvent::SessionReady(s(1)));
    rig.send(MachineEvent::HeldAudioSent);
    rig
}

fn ends_or_routes(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, Action::EndAudioStream(_) | Action::Route(_)))
}

#[test]
fn a_session_opens_as_soon_as_translation_is_on() {
    let rig = streaming();
    assert_eq!(rig.machine.route(), SendRoute::Send(s(1)));
    assert_eq!(rig.state(), SessionState::Streaming, "without any speech");
}

#[test]
fn a_ten_second_pause_does_not_end_the_stream() {
    let mut rig = streaming();
    rig.at(1_000, MachineEvent::SpeechStarted);
    rig.at(5_000, MachineEvent::AudibleOutput(s(1)));
    rig.at(6_000, MachineEvent::SpeechEnded);
    let actions = rig.tick_to(16_000);
    assert!(!ends_or_routes(&actions), "{actions:?}");
    assert_eq!(rig.machine.route(), SendRoute::Send(s(1)));
    assert!(rig.at(16_000, MachineEvent::SpeechStarted).is_empty());
    assert_eq!(rig.state(), SessionState::Streaming);
}

/// 30 s without speech, then the translation quiet for 2 s: the stream
/// ends; the session closes when idle, and speech opens a new one.
#[test]
fn the_stream_ends_after_a_long_silence_once_the_translation_is_quiet() {
    let mut rig = streaming();
    rig.at(1_000, MachineEvent::SpeechStarted);
    rig.at(6_000, MachineEvent::SpeechEnded);
    for ms in (6_500..=35_500).step_by(500) {
        let actions = rig.tick_to(ms);
        assert!(!ends_or_routes(&actions), "at {ms} ms: {actions:?}");
        rig.send(MachineEvent::AudibleOutput(s(1)));
    }
    assert!(!ends_or_routes(&rig.tick_to(37_400)), "still audible");
    let actions = rig.tick_to(37_500);
    assert_eq!(
        actions,
        [
            Action::EndAudioStream(s(1)),
            Action::Route(SendRoute::Discard)
        ]
    );
    assert_eq!(rig.state(), SessionState::Idle);
    let actions = rig.tick_to(127_500);
    assert!(has(&actions, Action::Close(s(1))), "idle close");
    assert_eq!(rig.state(), SessionState::Dormant);
    assert!(rig.tick_to(200_000).is_empty(), "nobody speaks");
    let actions = rig.at(200_000, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(2))), "{actions:?}");
}

/// An application that never makes a sound: the stream ends 30 s after
/// translation was switched on; the held audio's flush (at 300 ms) does
/// not restart those 30 s.
#[test]
fn a_silent_application_ends_the_stream_after_the_idle_time() {
    let mut rig = streaming();
    assert!(!ends_or_routes(&rig.tick_to(29_900)));
    assert!(has(&rig.tick_to(30_000), Action::EndAudioStream(s(1))));
}

/// A translation that never falls quiet: the stream ends at the limit,
/// 30 s + 20 s after speech.
#[test]
fn endless_sound_ends_the_continuous_stream_at_its_limit() {
    let mut rig = streaming();
    rig.at(1_000, MachineEvent::SpeechStarted);
    rig.at(6_000, MachineEvent::SpeechEnded);
    let mut ended = None;
    while rig.now < 60_000 && ended.is_none() {
        let actions = rig.tick_to(rig.now + 100);
        if has(&actions, Action::EndAudioStream(s(1))) {
            ended = Some(rig.now);
        }
        rig.send(MachineEvent::AudibleOutput(s(1)));
    }
    assert_eq!(ended, Some(56_000));
}

/// A language change in a pause: B takes the audio at once, A is fed
/// silence until its translation is quiet, and only then is its stream
/// ended and the session closed, 1.5 s after A's last sound once B is
/// heard.
#[test]
fn a_switch_feeds_the_replaced_session_until_it_is_quiet() {
    let mut rig = streaming();
    rig.at(1_000, MachineEvent::SpeechStarted);
    rig.at(2_000, MachineEvent::SpeechEnded);
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let actions = rig.at(2_600, MachineEvent::SessionReady(s(2)));
    assert!(has(&actions, Action::Route(SendRoute::Send(s(2)))));
    assert!(!has(&actions, Action::EndAudioStream(s(1))), "A still fed");
    assert_eq!(rig.machine.drain_feed(), Some(s(1)));
    assert_eq!(rig.state(), SessionState::Streaming);
    assert_eq!(rig.machine.sessions_in_use(), 2);

    rig.at(3_000, MachineEvent::AudibleOutput(s(1)));
    rig.at(3_100, MachineEvent::AudibleOutput(s(2)));
    // Fed silence, A answers all it was sent: once B has sound waiting,
    // A's quiet after its last sound (`drain_successor_quiet`) suffices,
    // with no wait after the switch.
    let actions = rig.tick_to(4_400);
    assert!(!has(&actions, Action::EndAudioStream(s(1))), "{actions:?}");
    let actions = rig.tick_to(4_500);
    assert!(has(&actions, Action::EndAudioStream(s(1))), "{actions:?}");
    assert!(has(&actions, Action::Close(s(1))), "{actions:?}");
    assert_eq!(rig.machine.drain_feed(), None);
    assert_eq!(rig.machine.route(), SendRoute::Send(s(2)));
}

/// Continuous sending chosen while the session is idle between phrases:
/// the stream opens again at once, without waiting for speech.
#[test]
fn choosing_continuous_sending_while_idle_sends_again() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::SpeechEnded);
    let actions = rig.tick_to(5_000);
    assert!(has(&actions, Action::EndAudioStream(s(1))), "{actions:?}");
    assert_eq!(rig.state(), SessionState::Idle);
    rig.machine.set_gating(SendGating::Continuous, at(rig.now));
    let actions = rig.tick_to(rig.now + 100);
    assert!(
        has(&actions, Action::Route(SendRoute::Send(s(1)))),
        "{actions:?}"
    );
    assert_eq!(rig.state(), SessionState::Streaming);
}

/// Sound detected as speech for ever (music, noise) but never translated:
/// the stream ends `continuous_silence_max` (5 min) after the last
/// translated sound, and opens again on the next speech.
#[test]
fn endless_speech_without_translation_ends_at_the_ceiling() {
    let mut rig = streaming();
    rig.at(1_000, MachineEvent::SpeechStarted);
    rig.at(200_000, MachineEvent::AudibleOutput(s(1)));
    assert!(!ends_or_routes(&rig.tick_to(499_900)));
    let actions = rig.tick_to(500_000);
    assert!(has(&actions, Action::EndAudioStream(s(1))), "{actions:?}");
    assert!(
        has(&actions, Action::Route(SendRoute::Discard)),
        "{actions:?}"
    );
    assert!(!ends_or_routes(&rig.tick_to(520_000)), "not reopened");
    rig.at(520_000, MachineEvent::SpeechEnded);
    // Brief speech (a beat of music): sent as when sending speech only,
    // the stream ending after its tail.
    let actions = rig.at(521_000, MachineEvent::SpeechStarted);
    assert!(
        has(&actions, Action::Route(SendRoute::Send(s(1)))),
        "{actions:?}"
    );
    rig.at(521_500, MachineEvent::SpeechEnded);
    assert!(!ends_or_routes(&rig.tick_to(525_400)));
    assert!(has(&rig.tick_to(525_500), Action::EndAudioStream(s(1))));
    // Long "speech" never translated (music): still speech only.
    rig.at(530_000, MachineEvent::SpeechStarted);
    rig.tick_to(535_000);
    rig.at(535_000, MachineEvent::SpeechEnded);
    assert!(!ends_or_routes(&rig.tick_to(538_900)));
    assert!(has(&rig.tick_to(539_000), Action::EndAudioStream(s(1))));
    // Speech translated with sound brings continuous sending back: no end
    // after its tail.
    rig.at(540_000, MachineEvent::SpeechStarted);
    rig.at(541_000, MachineEvent::AudibleOutput(s(1)));
    rig.at(541_500, MachineEvent::SpeechEnded);
    assert!(!ends_or_routes(&rig.tick_to(560_000)), "continuous again");
    assert_eq!(rig.state(), SessionState::Streaming);
}

/// Translation blocked for longer than `continuous_idle`, then unblocked:
/// continuous sending opens a session again as when switched on.
#[test]
fn unblocking_counts_as_switching_on_again() {
    let mut rig = streaming();
    rig.at(1_000, MachineEvent::Block(BlockCause::Budget));
    rig.closed(s(1));
    rig.at(100_000, MachineEvent::Unblock);
    let actions = rig.tick_to(100_100);
    assert!(has(&actions, Action::Open(s(2))), "{actions:?}");
}
