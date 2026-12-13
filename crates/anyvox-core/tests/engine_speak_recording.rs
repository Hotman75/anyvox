//! J3-17: the "speak" mode to a file, through the engine on fake time: the
//! translation is kept in memory (no output stream, nothing missing), only
//! its audible part, bounded; once stopped it is lent until discarded, and
//! a new start waits for it to be deleted.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::assembly::VoiceOutput;
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::recording::RecordingState;
use anyvox_core::api::reply::Reply;
use anyvox_core::error::ErrorCode;
use anyvox_core::pipeline::recording::{MAX_RECORDING, RecordedAudio};
use engine_support::Harness;
use engine_support::speak::{echo, quiet, recording, talk, voice};
use std::sync::Arc;

fn take(h: &mut Harness) -> Result<Arc<RecordedAudio>, ErrorCode> {
    let (reply, answer) = Reply::channel();
    h.command(EngineCommand::TakeRecording(reply));
    answer.recv().expect("answered")
}

fn errors(h: &Harness) -> Vec<ErrorCode> {
    h.events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::Error { code, .. } => Some(*code),
            _ => None,
        })
        .collect()
}

#[test]
fn the_translation_is_kept_in_memory_without_any_output() {
    let mut h = recording(MAX_RECORDING);
    let cable_written = h.cable().map_or(0, |c| c.written_count());
    let voice_setup = h.snapshot().assembly.voice.clone().expect("voice chain");
    assert_eq!(voice_setup.output, VoiceOutput::Memory);
    assert_eq!(h.snapshot().devices.in_use.voice_output, None);
    assert_eq!(take(&mut h), Err(ErrorCode::RecordingUnavailable));

    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.snapshot().recording.state, RecordingState::Recording);
    let mut echo = echo();
    talk(
        &mut h,
        &mut echo,
        &[quiet(1.0), voice(2.0), quiet(5.0)].concat(),
    );
    h.command(EngineCommand::SetTranslationEnabled(false));

    assert!(errors(&h).is_empty(), "nothing missing: {:?}", errors(&h));
    assert_eq!(
        h.cable().map_or(0, |c| c.written_count()),
        cable_written,
        "nothing on the cable"
    );
    let snapshot = h.snapshot().recording;
    assert_eq!(snapshot.state, RecordingState::Ready);
    let recorded = take(&mut h).expect("kept");
    assert_eq!(snapshot.duration, recorded.duration());
    // About the 2 s spoken, the silence around it dropped.
    assert!(
        recorded.duration() >= Duration::from_millis(1500)
            && recorded.duration() <= Duration::from_millis(2600),
        "{:?}",
        recorded.duration()
    );
    assert!(recorded.to_vec().iter().any(|s| s.unsigned_abs() > 10_000));
    assert!(take(&mut h).is_ok(), "lent, still kept");

    h.command(EngineCommand::DiscardRecording);
    assert_eq!(h.snapshot().recording.state, RecordingState::Empty);
    assert_eq!(take(&mut h), Err(ErrorCode::RecordingUnavailable));
}

#[test]
fn a_new_start_waits_for_the_recording_to_be_deleted() {
    let mut h = recording(MAX_RECORDING);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo, &[voice(2.0), quiet(4.0)].concat());
    h.command(EngineCommand::SetTranslationEnabled(false));
    let first = take(&mut h).expect("kept");

    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(errors(&h), [ErrorCode::RecordingPending]);
    assert!(!h.snapshot().translation_enabled, "not started");
    assert_eq!(h.snapshot().recording.state, RecordingState::Ready);
    h.command(EngineCommand::ToggleTranslation);
    assert!(!h.snapshot().translation_enabled, "the toggle too");
    assert!(Arc::ptr_eq(&take(&mut h).expect("still kept"), &first));

    h.command(EngineCommand::DiscardRecording);
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.snapshot().recording.state, RecordingState::Recording);
    talk(&mut h, &mut echo, &[voice(1.0), quiet(4.0)].concat());
    h.command(EngineCommand::SetTranslationEnabled(false));
    let second = take(&mut h).expect("kept");
    assert!(second.duration() < first.duration(), "the new one only");
}

#[test]
fn only_the_saved_recording_is_discarded() {
    let mut h = recording(MAX_RECORDING);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo, &[voice(1.0), quiet(4.0)].concat());
    h.command(EngineCommand::SetTranslationEnabled(false));
    let kept = take(&mut h).expect("kept");

    let other = Arc::new((*kept).clone());
    h.command(EngineCommand::DiscardRecordingIf(other));
    assert_eq!(
        h.snapshot().recording.state,
        RecordingState::Ready,
        "not that one"
    );
    h.command(EngineCommand::DiscardRecordingIf(kept));
    assert_eq!(h.snapshot().recording.state, RecordingState::Empty);
}

#[test]
fn every_change_of_the_recording_is_an_event() {
    let mut h = recording(MAX_RECORDING);
    let mut echo = echo();
    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo, &[voice(2.0), quiet(4.0)].concat());
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.command(EngineCommand::SetRecordingSaving(true));
    assert!(h.snapshot().recording.saving);
    h.command(EngineCommand::SetRecordingSaving(false));
    h.command(EngineCommand::DiscardRecording);

    let changes: Vec<_> = h
        .events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::RecordingChanged(r) => Some(*r),
            _ => None,
        })
        .collect();
    assert_eq!(
        changes.first().map(|r| r.state),
        Some(RecordingState::Recording)
    );
    let growing = changes
        .iter()
        .filter(|r| r.state == RecordingState::Recording)
        .count();
    assert!((2..=4).contains(&growing), "about once a second: {growing}");
    let tail: Vec<_> = changes
        .iter()
        .rev()
        .take(4)
        .rev()
        .map(|r| (r.state, r.saving))
        .collect();
    assert_eq!(
        tail,
        [
            (RecordingState::Ready, false),
            (RecordingState::Ready, true),
            (RecordingState::Ready, false),
            (RecordingState::Empty, false),
        ]
    );
    assert_eq!(h.snapshot().recording, changes[changes.len() - 1]);
}

#[test]
fn a_full_recording_stops_translation() {
    let mut h = recording(Duration::from_secs(3));
    let mut echo = echo();
    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo, &[voice(6.0), quiet(4.0)].concat());

    assert!(errors(&h).contains(&ErrorCode::RecordingFull));
    assert!(!h.snapshot().translation_enabled, "translation stopped");
    let recorded = take(&mut h).expect("kept up to the bound");
    assert_eq!(recorded.duration(), Duration::from_secs(3));
    assert_eq!(h.snapshot().recording.state, RecordingState::Ready);
}

#[test]
fn leaving_the_mode_keeps_the_recording() {
    let mut h = recording(MAX_RECORDING);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo, &[voice(2.0), quiet(4.0)].concat());
    h.command(EngineCommand::SetMode(
        anyvox_core::config::mode::Mode::Call,
    ));
    assert_eq!(h.snapshot().recording.state, RecordingState::Ready);
    assert!(take(&mut h).is_ok());
}
