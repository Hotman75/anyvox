//! How the engine is assembled for the current mode: which of its two
//! chains run and how. The voice chain carries the user's voice (the
//! microphone) to an output; the listening chain carries an application's
//! sound to the headphones. Decided by
//! [`assemble`](crate::engine::assembly::assemble), applied by the engine.

use crate::ports::app_audio::AppId;
use crate::ports::devices::DeviceId;

/// Where the voice chain plays the translation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum VoiceOutput {
    /// The virtual cable, heard by the call as a microphone.
    Cable,
    /// A playback device; `None` follows the Windows default (never the
    /// cable).
    Device(Option<DeviceId>),
    /// Kept in memory ("speak" to a file): no output stream.
    Memory,
}

/// How the voice chain plays the translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoicePlayback {
    /// As it comes, mixed in real time.
    Continuous,
    /// Each sentence once it is over, never the original voice.
    BySentence,
    /// What was said, once the user says they are done, never the original
    /// voice ([`EngineCommand::FinishTryVoice`](crate::api::command::EngineCommand::FinishTryVoice)).
    OnRequest,
}

/// Whether the user's own voice is heard on the voice chain's output
/// before the translation starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OriginalVoice {
    /// The original voice plays until the translation takes over.
    Pass,
    /// Only the translation is played.
    Mute,
}

/// When the microphone is closed to the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MicClosing {
    /// Never.
    Never,
    /// While the listening chain's translation plays on the loudspeakers
    /// (speaker mode).
    WhileListenPlays,
    /// While the voice chain's own translation plays on a device and a
    /// little after (the "speak" mode's echo guard, hypothesis H35).
    WhileOwnOutputPlays,
}

/// The voice chain, when it runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VoiceSetup {
    /// Where the translation plays.
    pub output: VoiceOutput,
    /// How it plays.
    pub playback: VoicePlayback,
    /// Whether the original voice is heard.
    pub original: OriginalVoice,
    /// When the microphone is closed.
    pub mic_closing: MicClosing,
    /// Translates as long as the mode lasts, without the global switch.
    pub always_on: bool,
}

/// The listening chain, when it runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListenSetup {
    /// Application listened to; nothing is heard until one is chosen.
    pub app: Option<AppId>,
    /// Whether the application is lowered while its translation plays.
    pub voice_over: bool,
}

/// Both chains of the current mode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Assembly {
    /// The voice chain, if it runs.
    pub voice: Option<VoiceSetup>,
    /// The listening chain, if it runs.
    pub listen: Option<ListenSetup>,
}

impl Assembly {
    /// Whether the mode translates without the global switch ("try my
    /// voice").
    pub fn always_on(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.always_on)
    }

    /// Whether the listened application is lowered while its translation
    /// plays.
    pub fn voice_over(&self) -> bool {
        self.listen
            .as_ref()
            .is_some_and(|listen| listen.voice_over && listen.app.is_some())
    }
}
