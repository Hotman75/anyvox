//! Applies the assembly of the current mode ([`assemble`]) to both
//! directions: which run under the switch, where they listen and play, how
//! the voice chain plays and when its microphone closes. The outbound
//! direction carries the voice chain, the inbound one the listening chain.

use crate::api::assembly::{Assembly, MicClosing, OriginalVoice, VoiceOutput, VoicePlayback};
use crate::config::mode::Mode;
use crate::echo::mic_gate::GateMode;
use crate::engine::assembly::assemble;
use crate::engine::device_watch::{resolve_cable, resolve_headphones, resolve_speak_output};
use crate::engine::engine::Engine;
use crate::engine::source_target::SourceTarget;
use crate::error::ErrorCode;
use crate::pipeline::send_gating::SendGating;
use crate::pipeline::whole_sentence::SentenceEnd;
use crate::ports::devices::DeviceId;

impl Engine {
    /// Recomputes the assembly from the mode, the settings and the devices
    /// present: nothing is heard from the virtual cable, so the microphone
    /// needs no closing while the translation plays there.
    pub(super) fn reassemble(&mut self) {
        self.assembly = assemble(self.snapshot.mode, &self.snapshot.settings);
        let to_cable = self.voice_plays_on_cable();
        if let Some(voice) = &mut self.assembly.voice
            && to_cable
            && voice.mic_closing == MicClosing::WhileOwnOutputPlays
        {
            voice.mic_closing = MicClosing::Never;
        }
        if self.snapshot.assembly != self.assembly {
            self.snapshot.assembly = self.assembly.clone();
            self.changed = true;
        }
    }

    /// The chains of the current mode.
    pub(super) fn assembly(&self) -> &Assembly {
        &self.assembly
    }

    /// Switches each chain on or off: one translating as long as the mode
    /// lasts runs at once, the others with the global switch; the
    /// listening chain also needs an application. The
    /// listened application is set back to its own level as soon as the
    /// voice-over stops. The "listen" mode sends its application's sound
    /// continuously (a session opens at once and its stream stays open
    /// through the speaker's pauses); every other chain sends speech only.
    pub(super) fn apply_activity(&mut self) {
        let gating = self.listen_gating();
        self.inbound.set_gating(gating, &mut self.events);
        let on = self.toggle.is_on();
        let voice = self
            .assembly
            .voice
            .as_ref()
            .is_some_and(|voice| voice.always_on || on);
        let listen = self
            .assembly
            .listen
            .as_ref()
            .is_some_and(|listen| on && listen.app.is_some());
        let now = self.deps.clock.now();
        self.outbound.set_active(voice, now, &mut self.events);
        self.inbound.set_active(listen, now, &mut self.events);
        // By sentence, the sentence sink runs while the voice chain
        // translates (as long as the mode lasts for "try my voice").
        if let Some(end) = self.sentence_end() {
            self.outbound
                .set_whole_sentence(voice.then_some(end), now, &mut self.events);
        }
        if !self.is_listening() {
            self.restore_listen_volume();
        }
        self.sync_recording();
    }

    /// How the listening chain sends: continuously in the "listen" mode
    /// (decided on 14/12/2026: pauses of a talk or a video are part of the
    /// speech), speech only in a call.
    fn listen_gating(&self) -> SendGating {
        if self.snapshot.mode == Mode::Listen {
            SendGating::Continuous
        } else {
            SendGating::Speech
        }
    }

    /// Where the listening chain listens: its application, once chosen.
    pub(super) fn inbound_source(&self) -> Option<SourceTarget> {
        self.assembly
            .listen
            .as_ref()
            .and_then(|listen| listen.app.clone())
            .map(SourceTarget::App)
    }

    /// The voice chain's output, resolved on the devices present, and the
    /// error reported while it is missing; `None` without a voice chain or
    /// when it keeps the translation in memory ([`Engine::voice_to_memory`]).
    pub(super) fn voice_output(&self) -> Option<(Option<DeviceId>, ErrorCode)> {
        let devices = &self.snapshot.devices;
        let cable = resolve_cable(&devices.virtual_mic);
        let voice = self.assembly.voice.as_ref()?;
        Some(match &voice.output {
            VoiceOutput::Cable => (cable, ErrorCode::VirtualMicMissing),
            VoiceOutput::Device(selected) => {
                // Only the "speak" mode may play on the cable.
                let resolve = if self.snapshot.mode == Mode::Speak {
                    resolve_speak_output
                } else {
                    resolve_headphones
                };
                (
                    resolve(&devices.render, selected.as_ref(), cable.as_ref()),
                    ErrorCode::DeviceNotFound,
                )
            }
            VoiceOutput::Memory => return None,
        })
    }

    /// Whether the voice chain's output is the virtual cable.
    fn voice_plays_on_cable(&self) -> bool {
        let cable = resolve_cable(&self.snapshot.devices.virtual_mic);
        cable.is_some()
            && self
                .voice_output()
                .is_some_and(|(output, _)| output == cable)
    }

    /// Whether the voice chain keeps its translation in memory (no output
    /// stream).
    pub(super) fn voice_to_memory(&self) -> bool {
        self.assembly
            .voice
            .as_ref()
            .is_some_and(|voice| voice.output == VoiceOutput::Memory)
    }

    /// Whether a chain of the mode misses a stream, so devices are scanned
    /// again.
    pub(super) fn streams_missing(&self) -> bool {
        let voice_missing = if self.voice_to_memory() {
            !self.outbound.source_open()
        } else {
            !self.outbound.streams_complete()
        };
        (self.assembly.voice.is_some() && voice_missing)
            || (self.inbound_source().is_some() && !self.inbound.streams_complete())
    }

    /// What ends the voice chain's sentences; `None` when it plays
    /// continuously.
    fn sentence_end(&self) -> Option<SentenceEnd> {
        match self.assembly.voice.as_ref()?.playback {
            VoicePlayback::Continuous => None,
            VoicePlayback::BySentence => Some(SentenceEnd::OnPause),
            VoicePlayback::OnRequest => Some(SentenceEnd::OnRequest),
        }
    }

    /// Sets the voice chain's original voice and microphone closing for a
    /// new mode; its sentence sink follows its activity
    /// ([`Engine::apply_activity`], called next).
    pub(super) fn enter_assembly(&mut self) {
        let muted = self
            .assembly
            .voice
            .as_ref()
            .is_some_and(|voice| voice.original == OriginalVoice::Mute);
        self.outbound.set_original_muted(muted);
        self.apply_mic_closing();
    }

    /// Applies a change of the voice chain's output or playback within the
    /// mode (not translating): the sentence sink restarts as the new
    /// playback says and the output moves, its missing-device error
    /// reported anew.
    pub(super) fn reenter_assembly(&mut self) {
        let now = self.deps.clock.now();
        self.outbound
            .set_whole_sentence(None, now, &mut self.events);
        self.enter_assembly();
        self.outbound.forget_output_error();
        self.refresh_devices();
        self.apply_activity();
    }

    /// Closes the microphone as the voice chain says.
    pub(super) fn apply_mic_closing(&mut self) {
        let closing = self
            .assembly
            .voice
            .as_ref()
            .map_or(MicClosing::Never, |voice| voice.mic_closing);
        self.outbound.set_mic_closing(match closing {
            MicClosing::Never => GateMode::Open,
            MicClosing::WhileListenPlays => GateMode::OtherPlays,
            MicClosing::WhileOwnOutputPlays => GateMode::OwnPlays,
        });
    }
}
