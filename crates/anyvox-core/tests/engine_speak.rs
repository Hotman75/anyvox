//! J3-17: the "speak" mode through the engine, on fake time: the user's
//! voice translated to a device, continuously (never the original, the
//! microphone closed while the translation plays unless the user listens
//! with headphones) or sentence by sentence; its output and playback locked
//! while translating; languages changed live through a new session.

mod engine_support;

use anyvox_core::api::assembly::{MicClosing, VoiceOutput, VoicePlayback};
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::try_voice::TryVoicePhase;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::config::speak::{SpeakOutput, SpeakPlayback};
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::virtual_mic::VirtualMicStatus;
use engine_support::speak::{echo, quiet, speaking, talk, voice};
use engine_support::{CABLE, HEADPHONES, MIC, block_peaks};
use std::time::Duration;

use anyvox_testkit::signals;

/// Sent chunks that carried no sound (the microphone closed).
fn quiet_chunks(h: &engine_support::Harness) -> usize {
    h.service
        .sessions()
        .iter()
        .flat_map(|s| s.sent_log())
        .filter(|chunk| chunk.samples.iter().all(|s| s.unsigned_abs() < 300))
        .count()
}

#[test]
fn plays_the_translation_on_the_device_never_the_original() {
    let mut h = speaking(SpeakPlayback::Continuous, false);
    let cable_written = h.cable().map_or(0, |c| c.written_count());
    let voice_setup = h.snapshot().assembly.voice.clone().expect("voice chain");
    assert_eq!(voice_setup.output, VoiceOutput::Device(None));
    assert_eq!(voice_setup.playback, VoicePlayback::Continuous);
    assert_eq!(voice_setup.mic_closing, MicClosing::Never, "guard off");
    let in_use = &h.snapshot().devices.in_use;
    assert_eq!(
        in_use.voice_output.as_ref().map(|d| d.name.as_str()),
        Some(HEADPHONES)
    );
    assert_eq!(
        in_use.microphone.as_ref().map(|d| d.name.as_str()),
        Some(MIC)
    );
    assert_eq!(in_use.listen_output, None);

    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = echo();
    let signal = [quiet(1.0), voice(2.0), quiet(4.0)].concat();
    talk(&mut h, &mut echo, &signal);

    let peaks = block_peaks(&h.heard());
    let first = peaks
        .iter()
        .position(|p| *p > 0.01)
        .expect("translation heard");
    assert!(
        first >= 130,
        "the original voice was heard at block {first}"
    );
    assert!(
        peaks.iter().any(|p| (*p - 0.5).abs() < 0.03),
        "the translation is heard"
    );
    assert_eq!(
        h.cable().map_or(0, |c| c.written_count()),
        cable_written,
        "nothing on the cable"
    );
}

#[test]
fn plays_the_translation_on_the_virtual_cable_when_chosen() {
    let mut h = speaking(SpeakPlayback::Continuous, false);
    let cable = DeviceId::new(CABLE);
    h.command(EngineCommand::SetSpeakOutput(SpeakOutput::Device(Some(
        cable.clone(),
    ))));
    h.step(&quiet(0.01));
    let in_use = &h.snapshot().devices.in_use;
    assert_eq!(in_use.voice_output.as_ref().map(|d| &d.id), Some(&cable));
    let heard = h.heard().len();
    let written = h.cable().expect("cable open").written_count();

    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo(), &[voice(2.0), quiet(3.0)].concat());

    let sink = h.cable().expect("cable open");
    assert!(sink.written_count() > written, "written on the cable");
    assert!(
        block_peaks(&h.heard()[heard..]).iter().all(|p| *p < 0.01),
        "nothing on the headphones"
    );
}

#[test]
fn the_echo_guard_closes_the_microphone_while_the_translation_plays() {
    let mut quiet_sent = Vec::new();
    for guard in [false, true] {
        let mut h = speaking(SpeakPlayback::Continuous, guard);
        let closing = h.snapshot().assembly.voice.as_ref().map(|v| v.mic_closing);
        let expected = if guard {
            MicClosing::WhileOwnOutputPlays
        } else {
            MicClosing::Never
        };
        assert_eq!(closing, Some(expected));
        h.command(EngineCommand::SetTranslationEnabled(true));
        let mut echo = echo();
        talk(&mut h, &mut echo, &[voice(4.0), quiet(3.0)].concat());
        quiet_sent.push(quiet_chunks(&h));
    }
    let [open, guarded] = quiet_sent[..] else {
        unreachable!()
    };
    assert!(
        guarded > open + 5,
        "the guard closes the microphone ({open} quiet chunks without, {guarded} with)"
    );
}

#[test]
fn the_echo_guard_leaves_the_microphone_open_on_the_virtual_cable() {
    let closing =
        |h: &engine_support::Harness| h.snapshot().assembly.voice.as_ref().map(|v| v.mic_closing);
    let mut quiet_sent = Vec::new();
    for guard in [false, true] {
        let mut h = speaking(SpeakPlayback::Continuous, guard);
        h.command(EngineCommand::SetSpeakOutput(SpeakOutput::Device(Some(
            DeviceId::new(CABLE),
        ))));
        h.step(&quiet(0.01));
        assert_eq!(closing(&h), Some(MicClosing::Never));
        h.command(EngineCommand::SetTranslationEnabled(true));
        talk(&mut h, &mut echo(), &[voice(4.0), quiet(3.0)].concat());
        quiet_sent.push(quiet_chunks(&h));
    }
    assert_eq!(quiet_sent[0], quiet_sent[1], "the guard mutes nothing");

    // The cable goes: the headphones take over, so the guard is back.
    let mut h = speaking(SpeakPlayback::Continuous, true);
    h.command(EngineCommand::SetSpeakOutput(SpeakOutput::Device(Some(
        DeviceId::new(CABLE),
    ))));
    h.devices.remove_device(&DeviceId::new(CABLE));
    h.devices.set_virtual_mic(VirtualMicStatus::Missing);
    h.step(&quiet(0.01));
    assert_eq!(closing(&h), Some(MicClosing::WhileOwnOutputPlays));
}

#[test]
fn the_echo_guard_changes_while_translating() {
    let mut h = speaking(SpeakPlayback::Continuous, true);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.command(EngineCommand::SetSpeakEchoGuard(false));
    assert!(!h.snapshot().settings.speak_echo_guard, "not locked");
    let closing = h.snapshot().assembly.voice.as_ref().map(|v| v.mic_closing);
    assert_eq!(closing, Some(MicClosing::Never));
}

#[test]
fn by_sentence_plays_each_sentence_once_it_is_over() {
    let mut h = speaking(SpeakPlayback::BySentence, true);
    let voice_setup = h.snapshot().assembly.voice.clone().expect("voice chain");
    assert_eq!(voice_setup.playback, VoicePlayback::BySentence);
    assert_eq!(
        voice_setup.mic_closing,
        MicClosing::Never,
        "nothing to guard"
    );
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = echo();
    let mut phases = Vec::new();
    for block in [quiet(1.0), voice(2.0), quiet(8.0)]
        .concat()
        .chunks(anyvox_core::audio::format::BLOCK_SAMPLES)
    {
        echo.serve(&h);
        h.step(block);
        phases.push(h.snapshot().sentence.phase);
    }
    let playing = phases
        .iter()
        .position(|p| *p == TryVoicePhase::Playing)
        .expect("sentence played");
    assert!(playing >= 300, "after the end of speech, at {playing}");
    let peaks = block_peaks(&h.heard());
    let first = peaks.iter().position(|p| *p > 0.01).expect("heard");
    assert!(first >= playing, "nothing before the end ({first})");
}

#[test]
fn output_and_playback_are_locked_while_translating() {
    let mut h = speaking(SpeakPlayback::Continuous, true);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.events.clear();
    h.command(EngineCommand::SetSpeakOutput(SpeakOutput::File));
    h.command(EngineCommand::SetSpeakPlayback(SpeakPlayback::BySentence));
    let refusals = h
        .events
        .iter()
        .filter(|e| {
            matches!(
                e,
                EngineEvent::Error {
                    direction: None,
                    code: ErrorCode::LockedWhileLive
                }
            )
        })
        .count();
    assert_eq!(refusals, 2);
    assert_eq!(h.snapshot().settings.speak_output, SpeakOutput::default());
    assert_eq!(
        h.snapshot().settings.speak_playback,
        SpeakPlayback::Continuous
    );
    // The same value again is never refused; once stopped, both change.
    h.events.clear();
    h.command(EngineCommand::SetSpeakPlayback(SpeakPlayback::Continuous));
    assert!(h.events.is_empty());
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.command(EngineCommand::SetSpeakPlayback(SpeakPlayback::BySentence));
    assert_eq!(
        h.snapshot().assembly.voice.as_ref().map(|v| v.playback),
        Some(VoicePlayback::BySentence)
    );
}

#[test]
fn changing_the_language_while_speaking_moves_to_a_new_session() {
    let mut h = speaking(SpeakPlayback::Continuous, false);
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = echo();
    // A voice with pauses: the new session takes over on one.
    let speech = signals::speech_like(
        anyvox_core::audio::format::INTERNAL_SAMPLE_RATE,
        Duration::from_secs(8),
        9,
    );
    let signal = [speech, quiet(4.0)].concat();
    for (step, block) in signal
        .chunks(anyvox_core::audio::format::BLOCK_SAMPLES)
        .enumerate()
    {
        if step == 300 {
            assert_eq!(h.service.opened(), 1);
            h.command(EngineCommand::SetLanguages(LanguagePair {
                mine: LanguageCode::new("fr").expect("valid"),
                theirs: LanguageCode::new("de").expect("valid"),
            }));
        }
        echo.serve(&h);
        h.step(block);
        assert!(h.service.open_now() <= 3);
    }
    let sessions = h.service.sessions();
    assert_eq!(sessions.len(), 2, "one session in the new language");
    assert_eq!(sessions[1].config().target_language.as_str(), "de");
    assert!(
        !sessions[1].sent_samples().is_empty(),
        "the voice went on to it"
    );
}
