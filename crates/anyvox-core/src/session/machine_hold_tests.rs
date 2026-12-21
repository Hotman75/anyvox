//! The user's pause (an aside during a call): nothing sent, no new
//! translation played, silence instead of the original voice, the session
//! kept open until the idle closure, and a resume that sends the next
//! speech at once.

use super::*;
use crate::pipeline::send_gating::SendGating;

/// Streaming on S1, answered, then the phrase over and its stream ended:
/// S1 idle at `now`.
pub(super) fn idle() -> Rig {
    let mut rig = Rig::streaming();
    rig.at(500, MachineEvent::AudibleOutput(s(1)));
    rig.at(1_000, MachineEvent::SpeechEnded);
    let actions = rig.tick_to(6_000);
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    assert_eq!(rig.state(), SessionState::Idle);
    rig
}

#[test]
fn pausing_a_stream_ends_it_and_stops_sending_and_playing() {
    let mut rig = Rig::streaming();
    rig.now = 1_000;
    let actions = rig.send(MachineEvent::Pause);
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    assert!(has(&actions, Action::Route(SendRoute::Discard)));
    assert!(has(&actions, Action::Play(PlayRoute::default())));
    assert!(!actions.iter().any(|a| matches!(a, Action::Close(_))));
    assert!(rig.machine.is_paused());
    // The queued translation finishes, then silence: never the original.
    assert_eq!(rig.machine.output(), OutputRoute::Translation);
    assert_eq!(rig.state(), SessionState::Idle);
}

#[test]
fn speech_during_the_pause_is_neither_sent_nor_opens_a_session() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    let mut actions = rig.at(8_000, MachineEvent::SpeechStarted);
    actions.extend(rig.tick_to(9_000));
    actions.extend(rig.send(MachineEvent::SpeechEnded));
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::Route(SendRoute::Send(_)) | Action::Open(_))),
        "{actions:?}"
    );
    assert_eq!(rig.machine.route(), SendRoute::Discard);
}

#[test]
fn a_pause_while_dormant_outputs_silence_and_opens_nothing() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.at(100, MachineEvent::Pause);
    let actions = rig.at(200, MachineEvent::SpeechStarted);
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
    rig.tick_to(10_000);
    assert_eq!(rig.state(), SessionState::Dormant);
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
}

#[test]
fn a_pause_while_waiting_for_a_session_never_plays_the_original() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    assert_eq!(rig.machine.route(), SendRoute::Hold);
    rig.at(100, MachineEvent::Pause);
    assert_eq!(
        rig.machine.route(),
        SendRoute::Discard,
        "held audio dropped"
    );
    // Past the connection silence, still no original voice.
    rig.tick_to(5_000);
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
    // The session opening is kept: ready, it waits without sending.
    let actions = rig.send(MachineEvent::SessionReady(s(1)));
    assert!(!has(&actions, Action::Route(SendRoute::Send(s(1)))));
    assert_eq!(rig.state(), SessionState::Idle);
    assert!(!rig.machine.awaits_held_audio());
}

#[test]
fn resuming_on_the_kept_session_sends_the_next_speech_at_once() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    rig.tick_to(30_000);
    let actions = rig.send(MachineEvent::Resume);
    assert!(!rig.machine.is_paused());
    assert!(!actions.iter().any(|a| matches!(a, Action::Close(_))));
    assert!(has(
        &actions,
        Action::Play(PlayRoute {
            current: Some(s(1)),
            next: None
        })
    ));
    let actions = rig.at(30_050, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
    assert_eq!(rig.state(), SessionState::Streaming);
}

#[test]
fn speech_going_on_at_the_resume_is_not_sent() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    rig.at(8_000, MachineEvent::SpeechStarted);
    rig.at(9_000, MachineEvent::Resume);
    rig.tick_to(9_500);
    assert_eq!(rig.machine.route(), SendRoute::Discard);
    // The end of the aside is not translated; the next speech is.
    rig.at(10_000, MachineEvent::SpeechEnded);
    let actions = rig.at(11_000, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
}

#[test]
fn a_long_pause_closes_the_session_without_an_error_and_stays_paused() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    let idle_close = Policy::default().idle_close.as_millis() as u64;
    // The stream ended after the speech tail (1_000 + 2 s at least) and by
    // 6_000: closed 90 s later, before the service's own closure after
    // 120 s without audio.
    let before = rig.tick_to(3_000 + idle_close - 100);
    assert!(!before.iter().any(|a| matches!(a, Action::Close(_))));
    let actions = rig.tick_to(6_000 + idle_close);
    assert!(has(&actions, Action::Close(s(1))));
    assert!(!actions.iter().any(|a| matches!(a, Action::ReportError(_))));
    rig.closed(s(1));
    assert_eq!(rig.state(), SessionState::Dormant);
    assert!(rig.machine.is_paused());
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
    // Resumed, the next speech opens a new session.
    rig.tick_to(200_000);
    rig.send(MachineEvent::Resume);
    let actions = rig.at(201_000, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(2))));
}

#[test]
fn a_pause_that_cut_a_phrase_still_translated_closes_on_resume() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::Pause);
    rig.at(1_500, MachineEvent::AudibleOutput(s(1)));
    // Resumed while the cut phrase may still be translated.
    let actions = rig.at(2_000, MachineEvent::Resume);
    assert!(has(&actions, Action::Close(s(1))));
    assert!(!actions.iter().any(|a| matches!(a, Action::ReportError(_))));
    assert_eq!(rig.state(), SessionState::Dormant);
    rig.closed(s(1));
    let actions = rig.at(2_500, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Open(s(2))));
}

#[test]
fn a_pause_that_cut_a_phrase_long_ago_resumes_warm() {
    let mut rig = Rig::streaming();
    rig.at(1_000, MachineEvent::Pause);
    rig.at(1_500, MachineEvent::AudibleOutput(s(1)));
    rig.tick_to(10_000);
    let actions = rig.send(MachineEvent::Resume);
    assert!(!actions.iter().any(|a| matches!(a, Action::Close(_))));
    let actions = rig.at(10_100, MachineEvent::SpeechStarted);
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
}

#[test]
fn continuous_sending_waits_for_the_resume() {
    let mut rig = Rig::new();
    rig.machine.set_gating(SendGating::Continuous, at(0));
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SessionReady(s(1)));
    rig.send(MachineEvent::HeldAudioSent);
    assert_eq!(rig.state(), SessionState::Streaming);
    let actions = rig.at(1_000, MachineEvent::Pause);
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    rig.tick_to(60_000);
    assert_eq!(rig.machine.route(), SendRoute::Discard);
    // Long past the continuous idle time: the resume opens the stream.
    let actions = rig.send(MachineEvent::Resume);
    assert!(has(&actions, Action::Route(SendRoute::Send(s(1)))));
}

#[test]
fn switched_off_and_on_while_paused_stays_paused() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    rig.send(MachineEvent::Disable);
    assert_eq!(rig.machine.output(), OutputRoute::Original);
    rig.at(8_000, MachineEvent::Enable);
    assert!(rig.machine.is_paused());
    assert_eq!(rig.machine.output(), OutputRoute::Silence);
    let actions = rig.at(8_100, MachineEvent::SpeechStarted);
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
}

#[test]
fn pause_and_resume_twice_are_harmless() {
    let mut rig = idle();
    rig.at(7_000, MachineEvent::Pause);
    assert!(rig.at(7_100, MachineEvent::Pause).is_empty());
    rig.at(20_000, MachineEvent::Resume);
    assert!(rig.at(20_100, MachineEvent::Resume).is_empty());
    assert!(!rig.machine.is_paused());
}
