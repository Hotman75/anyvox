//! Transition table of [`Machine`], one test per row family.

use std::time::Duration;

use super::*;
use crate::error::ErrorCode;

const MIN: u64 = 60_000;
/// Default configuration debounce, in ms.
const DEBOUNCE: u64 = 400;

fn at(ms: u64) -> Timestamp {
    Timestamp::from_origin(Duration::from_millis(ms))
}

/// Session ids in opening order (S1, S2, ...).
fn s(n: u64) -> SessionId {
    let mut ids = SessionIds::default();
    let mut id = ids.next_id();
    for _ in 1..n {
        id = ids.next_id();
    }
    id
}

struct Rig {
    machine: Machine,
    now: u64,
}

impl Rig {
    fn new() -> Self {
        Self {
            machine: Machine::new(Policy::default()),
            now: 0,
        }
    }

    fn send(&mut self, event: MachineEvent) -> Vec<Action> {
        self.machine.handle(event, at(self.now))
    }

    fn at(&mut self, ms: u64, event: MachineEvent) -> Vec<Action> {
        self.now = ms;
        self.send(event)
    }

    /// Ticks every 100 ms up to `ms` included, collecting actions.
    fn tick_to(&mut self, ms: u64) -> Vec<Action> {
        let mut all = Vec::new();
        while self.now < ms {
            self.now = (self.now + 100).min(ms);
            all.extend(self.send(MachineEvent::Tick));
        }
        all
    }

    fn state(&self) -> SessionState {
        self.machine.state()
    }

    /// Changes the configuration and ticks until the change takes effect.
    fn config_changed(&mut self) -> Vec<Action> {
        let mut all = self.send(MachineEvent::ConfigChanged);
        let due = self.now + DEBOUNCE;
        all.extend(self.tick_to(due));
        all
    }

    /// The service confirms the closure of `session`.
    fn closed(&mut self, session: SessionId) -> Vec<Action> {
        self.send(MachineEvent::SessionClosed(session, CloseReason::Local))
    }

    /// Enabled, speaking, S1 ready at `now`.
    fn streaming() -> Self {
        let mut rig = Self::new();
        rig.send(MachineEvent::Enable);
        rig.send(MachineEvent::SpeechStarted);
        rig.send(MachineEvent::SessionReady(s(1)));
        // The engine reports the held audio sent as soon as its queue is empty.
        rig.send(MachineEvent::HeldAudioSent);
        assert_eq!(rig.state(), SessionState::Streaming);
        rig
    }
}

fn has(actions: &[Action], action: Action) -> bool {
    actions.contains(&action)
}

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

#[test]
fn key_and_configuration_block_without_retry() {
    // The quota is tried again once a minute (`machine_quota_tests.rs`).
    for (reason, cause) in [
        (CloseReason::KeyMissing, BlockCause::KeyMissing),
        (CloseReason::KeyRejected, BlockCause::KeyRejected),
        (CloseReason::Configuration, BlockCause::Configuration),
    ] {
        let mut rig = Rig::new();
        rig.send(MachineEvent::Enable);
        rig.send(MachineEvent::SpeechStarted);
        let actions = rig.send(MachineEvent::SessionClosed(s(1), reason));
        assert!(has(&actions, Action::ReportError(cause.error_code())));
        assert_eq!(rig.state(), SessionState::Blocked(cause));
        assert_eq!(rig.machine.output(), OutputRoute::Original, "never muted");
        assert_eq!(rig.machine.route(), SendRoute::Discard);
        let later = rig.tick_to(10 * MIN);
        assert!(later.is_empty(), "no retry: {later:?}");
        rig.send(MachineEvent::SpeechStarted);
        assert_eq!(rig.state(), SessionState::Blocked(cause));
    }
}

#[test]
fn budget_blocks_a_live_session_until_unblocked() {
    let mut rig = Rig::streaming();
    let actions = rig.send(MachineEvent::Block(BlockCause::Budget));
    assert!(has(&actions, Action::Close(s(1))));
    assert!(has(&actions, Action::ReportError(ErrorCode::BudgetReached)));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Budget));
    let actions = rig.send(MachineEvent::Unblock);
    assert!(!has(&actions, Action::Open(s(2))), "S1 still closing");
    assert_eq!(rig.state(), SessionState::Connecting);
    let actions = rig.closed(s(1));
    assert!(has(&actions, Action::Open(s(2))), "still speaking");
    assert_eq!(rig.state(), SessionState::Connecting);
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::SpeechEnded);
    rig.send(MachineEvent::Unblock);
    assert_eq!(rig.state(), SessionState::Dormant);
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::Disable);
    assert_eq!(rig.state(), SessionState::Off);
}

#[test]
fn block_while_connecting_or_backing_off() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::SpeechStarted);
    let actions = rig.send(MachineEvent::Block(BlockCause::Budget));
    assert!(has(&actions, Action::Close(s(1))));
    rig.closed(s(1));
    rig.send(MachineEvent::Unblock);
    rig.send(MachineEvent::SpeechStarted);
    rig.send(MachineEvent::SessionClosed(s(2), CloseReason::Network));
    rig.send(MachineEvent::Block(BlockCause::Quota));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
}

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
/// only the quiet since A's last sound counts.
#[test]
fn silent_successor_closes_a_after_the_drain_wait() {
    let mut rig = Rig::streaming();
    rig.now = 1_000;
    rig.config_changed();
    rig.send(MachineEvent::RenewalSlotGranted);
    let switch = 2_000;
    let actions = rig.at(switch, MachineEvent::SessionReady(s(2)));
    assert!(has(&actions, Action::EndAudioStream(s(1))));
    rig.at(switch + 500, MachineEvent::AudibleOutput(s(1)));
    assert!(rig.tick_to(switch + 3_400).is_empty());
    let actions = rig.tick_to(switch + 3_500);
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
    assert!(has(&actions, Action::EndAudioStream(s(1))));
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
    assert!(has(&actions, Action::EndAudioStream(s(1))));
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
    let actions = rig.tick_to(800);
    assert!(has(&actions, Action::Close(s(1))));
    assert!(!has(&actions, Action::Open(s(3))), "A still closing");
    let actions = rig.tick_to(1_000);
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

#[test]
fn a_closure_never_confirmed_is_forgotten() {
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::Unblock);
    assert_eq!(rig.machine.sessions_in_use(), 1, "S1 closing");
    assert!(
        rig.tick_to(4_900)
            .iter()
            .all(|a| !matches!(a, Action::Open(_)))
    );
    let actions = rig.tick_to(5_000);
    assert!(has(&actions, Action::Open(s(2))));
    assert!(!rig.machine.is_closing(s(1)));
}

#[test]
fn block_cause_survives_switching_off_and_on() {
    // Blocked, switched off, switched on: blocked again.
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Block(BlockCause::Budget));
    rig.send(MachineEvent::Disable);
    assert_eq!(rig.state(), SessionState::Off);
    let actions = rig.send(MachineEvent::Enable);
    assert!(!actions.iter().any(|a| matches!(a, Action::Open(_))));
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Budget));
    rig.closed(s(1));
    let actions = rig.send(MachineEvent::Unblock);
    assert!(has(&actions, Action::Open(s(2))), "still speaking");
}

#[test]
fn block_while_warm_is_reported_and_kept() {
    let mut rig = Rig::streaming();
    rig.send(MachineEvent::Disable);
    let actions = rig.send(MachineEvent::Block(BlockCause::KeyRejected));
    assert!(has(&actions, Action::Close(s(1))));
    assert!(has(
        &actions,
        Action::ReportError(ErrorCode::ApiKeyRejected)
    ));
    assert_eq!(rig.state(), SessionState::Off);
    rig.send(MachineEvent::Enable);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::KeyRejected));
}

#[test]
fn block_while_off_is_reported_and_kept_until_unblocked() {
    let mut rig = Rig::new();
    let actions = rig.send(MachineEvent::Block(BlockCause::Quota));
    assert_eq!(actions, [Action::ReportError(ErrorCode::QuotaExceeded)]);
    assert_eq!(rig.state(), SessionState::Off);
    rig.send(MachineEvent::Enable);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    rig.send(MachineEvent::SpeechStarted);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::Quota));
    assert_eq!(rig.machine.output(), OutputRoute::Original, "never muted");

    // Unblocked while off: switching on works again.
    rig.send(MachineEvent::Disable);
    rig.send(MachineEvent::Unblock);
    let actions = rig.send(MachineEvent::Enable);
    assert!(has(&actions, Action::Open(s(1))), "speaking");
}

#[test]
fn a_new_cause_replaces_the_old_one() {
    let mut rig = Rig::new();
    rig.send(MachineEvent::Enable);
    rig.send(MachineEvent::Block(BlockCause::Budget));
    assert!(rig.send(MachineEvent::Block(BlockCause::Budget)).is_empty());
    let actions = rig.send(MachineEvent::Block(BlockCause::KeyMissing));
    assert_eq!(actions, [Action::ReportError(ErrorCode::ApiKeyMissing)]);
    assert_eq!(rig.state(), SessionState::Blocked(BlockCause::KeyMissing));
}

/// Deterministic pseudo-random walk over every event: audio only ever goes
/// to the main session of a live phase, never in Dormant, Warm or Backoff.
#[test]
fn never_sends_outside_streaming() {
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    let mut rig = Rig::new();
    let mut opened: Vec<SessionId> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..200_000 {
        rig.now += next(3_000);
        let pick = |n: u64| opened.get(n as usize).copied().unwrap_or(s(1));
        let recent = opened.len().saturating_sub(1 + next(3) as usize) as u64;
        let event = match next(14) {
            0 => MachineEvent::Enable,
            1 => MachineEvent::Disable,
            2 | 3 => MachineEvent::SpeechStarted,
            4 => MachineEvent::SpeechEnded,
            5 => MachineEvent::ConfigChanged,
            6 if next(20) == 0 => MachineEvent::Block(BlockCause::Budget),
            6 => MachineEvent::Unblock,
            7 | 8 => MachineEvent::SessionReady(pick(recent)),
            9 => MachineEvent::SessionClosed(
                pick(recent),
                [
                    CloseReason::Network,
                    CloseReason::Deadline,
                    CloseReason::Inactivity,
                    CloseReason::Protocol,
                ][next(4) as usize],
            ),
            10 => MachineEvent::GoAway(pick(recent), Duration::from_secs(50)),
            11 => MachineEvent::AudibleOutput(pick(recent)),
            12 => MachineEvent::RenewalSlotGranted,
            _ => MachineEvent::Tick,
        };
        for action in rig.send(event) {
            if let Action::Open(id) = action {
                opened.push(id);
            }
        }
        let state = rig.state();
        seen.insert(std::mem::discriminant(&state));
        let share = 1 + usize::from(rig.machine.slot == Slot::Held);
        assert!(
            rig.machine.sessions_in_use() <= share,
            "{} sessions in use in {state:?}",
            rig.machine.sessions_in_use()
        );
        match rig.machine.route() {
            SendRoute::Send(_) => assert!(
                matches!(state, SessionState::Streaming | SessionState::Renewing),
                "sending in {state:?}"
            ),
            SendRoute::Hold => assert!(
                matches!(state, SessionState::Connecting | SessionState::Backoff),
                "holding in {state:?}"
            ),
            SendRoute::Discard => {}
        }
    }
    assert_eq!(seen.len(), 9, "every state visited");
}

#[path = "machine_pause_tests.rs"]
mod pause;

#[path = "machine_limits_tests.rs"]
mod limits;

#[path = "machine_tail_tests.rs"]
mod tail;

#[path = "machine_quota_tests.rs"]
mod quota;
