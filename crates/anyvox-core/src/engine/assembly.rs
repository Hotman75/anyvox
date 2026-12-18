//! Which chains run, and how, for a mode and the settings: a pure function,
//! applied by the engine (`apply_assembly.rs`).
//!
//! | Mode | Voice | Listening |
//! |---|---|---|
//! | Call, both | cable, continuous, original passes | call application, voice-over |
//! | Call, mine | idem | — |
//! | Call, other | — (neither microphone nor cable) | idem |
//! | Try my voice | headphones, by sentence, original muted, always on | — |
//! | Listen | — | listened application, voice-over |
//! | Speak | device (continuous or by sentence) or memory, original muted, echo guard | — |
//!
//! The voice-over of the call application rests on hypothesis H38 (the
//! other party's voice, captured once lowered, still translates well), not
//! validated: [`CALL_VOICE_OVER`] switches it off for good if it fails.

use crate::api::assembly::{
    Assembly, ListenSetup, MicClosing, OriginalVoice, VoiceOutput, VoicePlayback, VoiceSetup,
};
use crate::config::mode::Mode;
use crate::config::settings::Settings;
use crate::config::speak::{SpeakOutput, SpeakPlayback};

/// Whether the call application is lowered while the other party's
/// translation plays (hypothesis H38).
pub const CALL_VOICE_OVER: bool = true;

/// The chains of `mode` with `settings`.
pub fn assemble(mode: Mode, settings: &Settings) -> Assembly {
    let mic_closing = if settings.speaker_mode {
        MicClosing::WhileListenPlays
    } else {
        MicClosing::Never
    };
    match mode {
        Mode::Call => Assembly {
            voice: settings.call_scope.translates_mine().then_some(VoiceSetup {
                output: VoiceOutput::Cable,
                playback: VoicePlayback::Continuous,
                original: OriginalVoice::Pass,
                mic_closing,
                always_on: false,
            }),
            listen: settings.call_scope.translates_other().then(|| ListenSetup {
                app: settings.call_app.clone(),
                voice_over: CALL_VOICE_OVER,
            }),
        },
        Mode::TryVoice => Assembly {
            voice: Some(VoiceSetup {
                output: VoiceOutput::Device(settings.headphones.clone()),
                playback: VoicePlayback::BySentence,
                original: OriginalVoice::Mute,
                mic_closing,
                always_on: true,
            }),
            listen: None,
        },
        Mode::Listen => Assembly {
            voice: None,
            listen: Some(ListenSetup {
                app: settings.listen_app.clone(),
                voice_over: true,
            }),
        },
        Mode::Speak => Assembly {
            voice: Some(speak_voice(settings)),
            listen: None,
        },
    }
}

/// The "speak" mode's voice chain: to a device, continuously (the
/// microphone closed while the translation plays, unless the user listens
/// with headphones) or by sentence; or to memory.
fn speak_voice(settings: &Settings) -> VoiceSetup {
    let (output, playback) = match &settings.speak_output {
        SpeakOutput::Device(device) => (
            VoiceOutput::Device(device.clone()),
            match settings.speak_playback {
                SpeakPlayback::Continuous => VoicePlayback::Continuous,
                SpeakPlayback::BySentence => VoicePlayback::BySentence,
            },
        ),
        SpeakOutput::File => (VoiceOutput::Memory, VoicePlayback::Continuous),
    };
    let guarded = settings.speak_echo_guard
        && matches!(output, VoiceOutput::Device(_))
        && playback == VoicePlayback::Continuous;
    VoiceSetup {
        output,
        playback,
        original: OriginalVoice::Mute,
        mic_closing: if guarded {
            MicClosing::WhileOwnOutputPlays
        } else {
            MicClosing::Never
        },
        always_on: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::call_scope::CallScope;
    use crate::ports::app_audio::AppId;
    use crate::ports::devices::DeviceId;

    fn settings() -> Settings {
        Settings {
            call_scope: CallScope::Both,
            call_app: Some(AppId::new("call")),
            listen_app: Some(AppId::new("player")),
            headphones: Some(DeviceId::new("headset")),
            ..Settings::default()
        }
    }

    #[test]
    fn each_mode_has_its_chains() {
        let s = settings();
        // (mode, voice output, playback, listened app, voice-over, always on)
        let table = [
            (
                Mode::Call,
                Some((VoiceOutput::Cable, VoicePlayback::Continuous)),
                Some("call"),
                CALL_VOICE_OVER,
                false,
            ),
            (
                Mode::TryVoice,
                Some((
                    VoiceOutput::Device(Some(DeviceId::new("headset"))),
                    VoicePlayback::BySentence,
                )),
                None,
                false,
                true,
            ),
            (Mode::Listen, None, Some("player"), true, false),
            (
                Mode::Speak,
                Some((VoiceOutput::Device(None), VoicePlayback::Continuous)),
                None,
                false,
                false,
            ),
        ];
        for (mode, voice, app, voice_over, always_on) in table {
            let assembly = assemble(mode, &s);
            assert_eq!(
                assembly
                    .voice
                    .as_ref()
                    .map(|v| (v.output.clone(), v.playback)),
                voice,
                "{mode:?}"
            );
            assert_eq!(
                assembly.listen.as_ref().and_then(|l| l.app.clone()),
                app.map(AppId::new),
                "{mode:?}"
            );
            assert_eq!(assembly.voice_over(), voice_over, "{mode:?}");
            assert_eq!(assembly.always_on(), always_on, "{mode:?}");
        }
    }

    #[test]
    fn original_is_muted_only_by_sentence() {
        let s = settings();
        for mode in [Mode::Call, Mode::TryVoice] {
            let voice = assemble(mode, &s).voice.expect("voice chain");
            let muted = voice.original == OriginalVoice::Mute;
            assert_eq!(muted, voice.playback == VoicePlayback::BySentence);
        }
    }

    #[test]
    fn speaker_mode_closes_the_microphone() {
        let mut s = settings();
        let voice = |s: &Settings| assemble(Mode::Call, s).voice.expect("voice");
        assert_eq!(voice(&s).mic_closing, MicClosing::Never);
        s.speaker_mode = true;
        assert_eq!(voice(&s).mic_closing, MicClosing::WhileListenPlays);
    }

    #[test]
    fn speak_follows_its_output_playback_and_guard() {
        let mut s = settings();
        s.speaker_mode = true;
        let device = SpeakOutput::Device(Some(DeviceId::new("speakers")));
        // (output, playback, echo guard, voice output, voice playback, closing)
        let table = [
            (
                device.clone(),
                SpeakPlayback::Continuous,
                true,
                VoiceOutput::Device(Some(DeviceId::new("speakers"))),
                VoicePlayback::Continuous,
                MicClosing::WhileOwnOutputPlays,
            ),
            (
                device.clone(),
                SpeakPlayback::Continuous,
                false,
                VoiceOutput::Device(Some(DeviceId::new("speakers"))),
                VoicePlayback::Continuous,
                MicClosing::Never,
            ),
            (
                device,
                SpeakPlayback::BySentence,
                true,
                VoiceOutput::Device(Some(DeviceId::new("speakers"))),
                VoicePlayback::BySentence,
                MicClosing::Never,
            ),
            (
                SpeakOutput::File,
                SpeakPlayback::BySentence,
                true,
                VoiceOutput::Memory,
                VoicePlayback::Continuous,
                MicClosing::Never,
            ),
        ];
        for (output, playback, guard, voice_output, voice_playback, closing) in table {
            s.speak_output = output;
            s.speak_playback = playback;
            s.speak_echo_guard = guard;
            let voice = assemble(Mode::Speak, &s).voice.expect("voice chain");
            assert_eq!(voice.output, voice_output);
            assert_eq!(voice.playback, voice_playback);
            assert_eq!(voice.mic_closing, closing);
            assert_eq!(voice.original, OriginalVoice::Mute);
            assert!(!voice.always_on, "under the global switch");
        }
    }

    #[test]
    fn call_scope_chooses_the_chains() {
        let mut s = settings();
        // (scope, voice chain, listening chain)
        let table = [
            (CallScope::Both, true, true),
            (CallScope::Mine, true, false),
            (CallScope::Other, false, true),
        ];
        for (scope, voice, listen) in table {
            s.call_scope = scope;
            let assembly = assemble(Mode::Call, &s);
            assert_eq!(assembly.voice.is_some(), voice, "{scope:?}");
            assert_eq!(assembly.listen.is_some(), listen, "{scope:?}");
        }
    }

    #[test]
    fn scope_matters_only_in_a_call() {
        let mut s = settings();
        for mode in [Mode::TryVoice, Mode::Listen, Mode::Speak] {
            let both = assemble(mode, &s);
            s.call_scope = CallScope::Other;
            assert_eq!(assemble(mode, &s), both, "{mode:?}");
            s.call_scope = CallScope::Both;
        }
    }
}
