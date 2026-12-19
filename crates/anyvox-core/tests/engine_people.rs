//! Several people speaking in turn in the call, each translated with a
//! voice of their own: one session each, sent only what they say, and every
//! way back to a single voice.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::connection::ConnectionQuality;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::people::{PeopleFallback, PeopleState};
use anyvox_core::ports::voice_print::PrinterState;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::fake_sink::Recording;

use engine_support::people::{VOICES, voice};
use engine_support::sounds::{silence, speech};
use engine_support::{Echo, Harness, block_peaks};

/// Most silence sent after a turn, so that the service ends the sentence
/// (`speech_tail`, then `tail_quiet` after the translation's last sound,
/// itself up to a second later for first words that waited for their voice).
const TURN_END: f32 = 5.0;

fn echo() -> Echo {
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.2]);
    echo.answer_silence = false;
    echo
}

/// Translation on, the option on, and a moment of silence.
fn started() -> (Harness, Echo) {
    let mut h = Harness::with_people();
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_person(&mut echo, 0, &silence(1));
    (h, echo)
}

fn loudest(h: &Harness, from: usize) -> f32 {
    block_peaks(&h.heard()[from..])
        .into_iter()
        .fold(0.0, f32::max)
}

/// Whether speech is still translated and heard.
fn still_translates(h: &mut Harness, echo: &mut Echo) -> bool {
    let from = h.heard().len();
    h.run_person(echo, 0, &speech(4, 30));
    h.run_person(echo, 0, &silence(3));
    loudest(h, from) > 0.1
}

#[test]
fn off_by_default_nothing_is_opened() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_person(&mut echo, 0, &speech(3, 1));
    h.run_person(&mut echo, 1, &speech(3, 2));
    assert_eq!(h.voice_prints.opened(), 0);
    assert_eq!(h.inbound_sessions().len(), 1);
    assert_eq!(h.people_state(), PeopleState::Off);
    assert!(h.snapshot().people.available);
}

#[test]
fn each_person_gets_a_session_with_a_voice_like_theirs() {
    let (mut h, mut echo) = started();
    assert_eq!(h.people_state(), PeopleState::On);
    for person in 0..4 {
        let from = h.heard().len();
        h.run_person(&mut echo, person, &speech(5, person as u64));
        assert!(loudest(&h, from) > 0.1, "person {person} is heard");
    }
    h.run_person(&mut echo, 3, &silence(3));
    // Even numbers are deep voices, odd ones high.
    for name in VOICES {
        assert_eq!(h.sessions_of(name).len(), 1, "{name}");
        let sent = h.seconds_sent(name);
        assert!((4.0..5.0 + TURN_END).contains(&sent), "{name}: {sent} s");
    }
    assert_eq!(h.inbound_sessions().len(), 4);
}

#[test]
fn the_first_words_go_to_the_one_who_says_them() {
    let (mut h, mut echo) = started();
    h.run_person(&mut echo, 0, &speech(4, 1));
    h.run_person(&mut echo, 1, &speech(4, 2));
    h.run_person(&mut echo, 1, &silence(3));
    let first = h.seconds_sent("deep-1");
    let second = h.seconds_sent("high-1");
    assert!(second > 3.9, "nothing of it is missing: {second} s");
    assert!(first < 4.0 + TURN_END, "nor went to the other: {first} s");
}

#[test]
fn what_is_said_is_sent_evenly() {
    let (mut h, mut echo) = started();
    for person in [0, 1] {
        h.run_person(&mut echo, person, &speech(6, 1));
    }
    for name in ["deep-1", "high-1"] {
        let log = h.sessions_of(name)[0].sent_log();
        let gaps: Vec<Duration> = log
            .windows(2)
            .map(|w| w[1].at.saturating_duration_since(w[0].at))
            .collect();
        let at_once = gaps.iter().filter(|gap| gap.is_zero()).count();
        assert_eq!(at_once, 0, "{name}");
        // Past what was held first, the pace of speech.
        let hurried = gaps[35..55]
            .iter()
            .filter(|gap| **gap < Duration::from_millis(80));
        assert_eq!(hurried.count(), 0, "{name}: {gaps:?}");
    }
}

#[test]
fn someone_coming_back_does_not_look_like_a_weak_connection() {
    let (mut h, mut echo) = started();
    for person in [0, 1, 0, 1, 0] {
        h.run_person(&mut echo, person, &speech(4, 5));
        h.run_person(&mut echo, person, &silence(1));
    }
    let weak = h.events.iter().any(|event| {
        matches!(
            event,
            EngineEvent::ConnectionChanged {
                quality: ConnectionQuality::Weak(_),
                ..
            }
        )
    });
    assert!(!weak);
}

#[test]
fn someone_coming_back_keeps_their_voice_and_session() {
    let (mut h, mut echo) = started();
    for person in [0, 1, 0, 1] {
        h.run_person(&mut echo, person, &speech(3, 5));
    }
    assert_eq!(h.sessions_of("deep-1").len(), 1);
    assert_eq!(h.sessions_of("high-1").len(), 1);
    assert_eq!(h.inbound_sessions().len(), 2);
}

#[test]
fn several_people_cost_one_turn_end_each_more_than_one() {
    let sent = |people: [usize; 4]| {
        let (mut h, mut echo) = started();
        for person in people {
            h.run_person(&mut echo, person, &speech(4, 7));
        }
        h.run_person(&mut echo, people[3], &silence(4));
        VOICES.iter().map(|name| h.seconds_sent(name)).sum::<f32>()
    };
    let (alone, four) = (sent([0; 4]), sent([0, 1, 2, 3]));
    assert!(
        four < alone + 3.0 * TURN_END,
        "{alone} s alone, {four} s for four"
    );
}

#[test]
fn everyone_counts_in_the_usage() {
    for second in [0, 1] {
        let (mut h, mut echo) = started();
        h.run_person(&mut echo, 0, &speech(4, 1));
        h.run_person(&mut echo, 0, &silence(6));
        let before = h.snapshot().usage;
        h.run_person(&mut echo, second, &speech(6, 2));
        assert_ne!(h.snapshot().usage, before, "person {second}");
    }
}

#[test]
fn what_is_said_while_getting_ready_waits_for_its_voice() {
    let mut h = Harness::with_people();
    let mut echo = echo();
    h.voice_prints.set_state(PrinterState::Preparing);
    h.voice_prints.set_lag(usize::MAX);
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.people_state(), PeopleState::Preparing);
    // A high voice: the first session's is deep.
    h.run_person(&mut echo, 1, &speech(3, 1));
    assert_eq!(h.seconds_sent("deep-1"), 0.0, "not sent to another voice");
    h.voice_prints.set_state(PrinterState::Running);
    h.voice_prints.set_lag(0);
    h.run_person(&mut echo, 1, &speech(3, 2));
    h.run_person(&mut echo, 1, &silence(3));
    assert_eq!(h.people_state(), PeopleState::On);
    assert_eq!(h.voice_prints.opened(), 1);
    assert_eq!(h.seconds_sent("deep-1"), 0.0, "one person, one voice");
    let sent = h.seconds_sent("high-1");
    assert!(sent > 5.9, "nothing of it is missing: {sent} s");
}

#[test]
fn too_long_to_get_ready_everyone_has_the_first_voice_meanwhile() {
    let mut h = Harness::with_people();
    let mut echo = echo();
    h.voice_prints.set_state(PrinterState::Preparing);
    h.voice_prints.set_lag(usize::MAX);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_person(&mut echo, 0, &speech(7, 1));
    assert_eq!(h.people_state(), PeopleState::Preparing);
    h.run_person(&mut echo, 1, &speech(3, 2));
    h.run_person(&mut echo, 1, &silence(3));
    assert_eq!(h.inbound_sessions().len(), 1);
    let sent = h.seconds_sent("deep-1");
    assert!(sent > 9.9, "nothing of it is missing: {sent} s");
    h.voice_prints.set_lag(0);
    h.voice_prints.set_state(PrinterState::Running);
    h.run_person(&mut echo, 1, &silence(12));
    assert_eq!(h.people_state(), PeopleState::On);
    assert_eq!(h.voice_prints.opened(), 1, "not loaded again");
}

#[test]
fn stopping_while_getting_ready_nothing_said_is_lost() {
    for option in [true, false] {
        let mut h = Harness::with_people();
        let mut echo = echo();
        h.voice_prints.set_state(PrinterState::Preparing);
        h.voice_prints.set_lag(usize::MAX);
        h.command(EngineCommand::SetTranslationEnabled(true));
        h.run_person(&mut echo, 0, &speech(3, 1));
        if option {
            h.command(EngineCommand::SetVoicePerPerson(false));
        } else {
            h.voice_prints.set_state(PrinterState::Failed);
        }
        h.run_person(&mut echo, 0, &silence(4));
        let sent: f32 = h
            .inbound_sessions()
            .iter()
            .map(|session| session.sent_samples().len() as f32 / 16_000.0)
            .sum();
        assert!(sent > 2.9, "{sent} s");
    }
}

#[test]
fn unavailable_it_is_said_and_the_usual_voice_is_kept() {
    let mut h = Harness::with_people();
    let mut echo = echo();
    h.voice_prints.set_available(false);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_person(&mut echo, 0, &speech(3, 1));
    h.run_person(&mut echo, 1, &speech(3, 2));
    assert_eq!(
        h.people_state(),
        PeopleState::FellBack(PeopleFallback::Unavailable)
    );
    assert!(!h.snapshot().people.available);
    let usual = h.snapshot().settings.voice_inbound.clone();
    let sessions = h.inbound_sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].config().voice, usual);

    // Asked for again once there, it starts during the call.
    h.voice_prints.set_available(true);
    h.command(EngineCommand::SetVoicePerPerson(true));
    h.run_person(&mut echo, 1, &silence(1));
    assert_eq!(h.people_state(), PeopleState::On);
}

#[test]
fn too_slow_it_gives_up_once_and_translates_on() {
    let (mut h, mut echo) = started();
    h.run_person(&mut echo, 0, &speech(3, 1));
    h.voice_prints.set_lag(20);
    h.run_person(&mut echo, 1, &speech(5, 2));
    let fallback = PeopleState::FellBack(PeopleFallback::TooSlow);
    assert_eq!(h.people_state(), fallback);
    let told = h
        .events
        .iter()
        .filter(|e| matches!(e, EngineEvent::PeopleChanged(s) if s.state == fallback))
        .count();
    assert_eq!(told, 1, "told once");
    h.run_person(&mut echo, 1, &silence(12));
    assert!(!h.voice_prints.is_open());
    assert!(still_translates(&mut h, &mut echo));

    // Switched off then on, it is tried again.
    h.voice_prints.set_lag(0);
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(h.people_state(), PeopleState::Off);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_person(&mut echo, 0, &silence(1));
    assert_eq!(h.people_state(), PeopleState::On);
}

#[test]
fn a_printer_that_stops_is_told() {
    let (mut h, mut echo) = started();
    h.voice_prints.set_state(PrinterState::Failed);
    h.run_person(&mut echo, 0, &silence(1));
    assert_eq!(
        h.people_state(),
        PeopleState::FellBack(PeopleFallback::Unavailable)
    );
    assert!(still_translates(&mut h, &mut echo));
}

#[test]
fn another_session_refused_everyone_shares_one_voice() {
    for reason in [CloseReason::Quota, CloseReason::ServiceUnavailable] {
        let (mut h, mut echo) = started();
        h.run_person(&mut echo, 0, &speech(3, 1));
        h.service.set_open_behavior(OpenBehavior::Fail(reason));
        for turn in 0..6 {
            h.run_person(&mut echo, 1, &speech(2, turn));
            h.run_person(&mut echo, 0, &speech(2, turn));
        }
        assert_eq!(
            h.people_state(),
            PeopleState::FellBack(PeopleFallback::SessionRefused),
            "{reason:?}"
        );
        assert_eq!(h.snapshot().inbound.last_error, None, "{reason:?}");
        assert_eq!(h.sessions_of("deep-1").len(), 1, "kept open: {reason:?}");
        h.service.set_open_behavior(OpenBehavior::Ready);
        h.run_person(&mut echo, 0, &silence(12));
        assert!(still_translates(&mut h, &mut echo), "{reason:?}");
    }
}

#[test]
fn tried_again_after_a_refusal_the_working_session_is_kept() {
    let (mut h, mut echo) = started();
    h.run_person(&mut echo, 0, &speech(3, 1));
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::Quota));
    for turn in 0..6 {
        h.run_person(&mut echo, 1, &speech(2, turn));
        h.run_person(&mut echo, 0, &speech(2, turn));
    }
    let refused = PeopleState::FellBack(PeopleFallback::SessionRefused);
    assert_eq!(h.people_state(), refused);

    // Still refused: the first person's session is not replaced.
    h.command(EngineCommand::SetVoicePerPerson(true));
    h.run_person(&mut echo, 0, &silence(12));
    assert_eq!(h.sessions_of("deep-1").len(), 1, "kept open");
    assert_eq!(h.snapshot().inbound.last_error, None);
    assert!(still_translates(&mut h, &mut echo));

    // Accepted again: each person has a voice again.
    h.service.set_open_behavior(OpenBehavior::Ready);
    h.command(EngineCommand::SetVoicePerPerson(true));
    h.run_person(&mut echo, 0, &silence(1));
    assert_eq!(h.people_state(), PeopleState::On);
    h.run_person(&mut echo, 1, &speech(3, 7));
    h.run_person(&mut echo, 1, &silence(3));
    assert_eq!(h.people_state(), PeopleState::On);
    assert_eq!(h.sessions_of("deep-1").len(), 1, "kept open");
}

#[test]
fn tried_again_after_being_too_slow_during_the_call() {
    let (mut h, mut echo) = started();
    h.voice_prints.set_lag(400);
    h.run_person(&mut echo, 0, &speech(12, 1));
    assert_eq!(
        h.people_state(),
        PeopleState::FellBack(PeopleFallback::TooSlow)
    );
    h.voice_prints.set_lag(0);
    h.command(EngineCommand::SetVoicePerPerson(true));
    h.run_person(&mut echo, 0, &silence(1));
    assert_eq!(h.people_state(), PeopleState::On);
    assert!(still_translates(&mut h, &mut echo));
}

#[test]
fn switched_off_during_the_call_nothing_said_is_lost() {
    let (mut h, mut echo) = started();
    h.run_person(&mut echo, 0, &speech(3, 1));
    h.run_person(&mut echo, 1, &speech(3, 2));
    h.command(EngineCommand::SetVoicePerPerson(false));
    assert_eq!(h.people_state(), PeopleState::Off);
    h.run_person(&mut echo, 1, &silence(12));
    assert!(!h.voice_prints.is_open());
    let second = h.seconds_sent("high-1");
    assert!(second > 2.9, "what was held back too: {second} s");
    assert!(still_translates(&mut h, &mut echo));
    let last = h.inbound_sessions().pop().expect("one");
    let usual = h.snapshot().settings.voice_inbound.clone();
    assert_eq!(last.config().voice, usual, "back to the usual voice");
}

#[test]
fn a_voice_chosen_for_a_person_is_used_and_can_be_given_back() {
    let (mut h, mut echo) = started();
    let choose = |person, voice| EngineCommand::SetPersonVoice { person, voice };
    h.command(choose(2, Some(voice("mine"))));
    assert_eq!(h.snapshot().people_voices[2], voice("mine"));
    h.run_person(&mut echo, 0, &speech(3, 1));
    h.run_person(&mut echo, 1, &speech(3, 2));
    assert_eq!(h.sessions_of("mine").len(), 1);
    h.command(choose(2, None));
    assert_eq!(h.snapshot().people_voices[2], voice("high-1"));
    // Nobody has this number: ignored.
    h.command(choose(9, None));
}

#[test]
fn translation_switched_off_closes_every_session() {
    let policy = Policy {
        warm_close: Duration::from_secs(3),
        ..Policy::default()
    };
    let mut h = Harness::with_people_under(policy, Recording::All);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    for person in 0..4 {
        h.run_person(&mut echo, person, &speech(4, person as u64));
    }
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert!(!h.voice_prints.is_open());
    h.run_person(&mut echo, 0, &silence(5));
    assert_eq!(h.service.open_now(), 0);
}

#[test]
fn a_deleted_key_closes_the_warm_sessions_of_everyone() {
    let (mut h, mut echo) = started();
    for person in 0..3 {
        h.run_person(&mut echo, person, &speech(4, person as u64));
    }
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.run_person(&mut echo, 0, &silence(1));
    assert!(h.service.open_now() >= 2, "still warm");
    let key = h.snapshot().api_keys.active;
    h.command(EngineCommand::ClearApiKey(key));
    h.run_person(&mut echo, 0, &silence(1));
    assert_eq!(h.service.open_now(), 0);
}

#[test]
fn renewed_sessions_keep_each_persons_voice() {
    let policy = Policy {
        renew_at_age: Duration::from_secs(30),
        assumed_lifetime: Duration::from_secs(60),
        switch_margin: Duration::from_secs(10),
        ..Policy::default()
    };
    let mut h = Harness::with_people_under(policy, Recording::CountersOnly);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut most = 0;
    for turn in 0..30 {
        h.run_person(&mut echo, turn % 3, &speech(4, turn as u64));
        most = most.max(h.service.open_now());
    }
    assert_eq!(h.people_state(), PeopleState::On);
    assert!(h.sessions_of("high-2").is_empty(), "three people only");
    for name in ["deep-1", "deep-2", "high-1"] {
        assert!(h.sessions_of(name).len() >= 2, "{name} renewed");
        assert!(h.seconds_sent(name) > 35.0, "{name}");
    }
    assert!(most <= 6, "{most}");
}
