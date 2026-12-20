//! State of the "try my voice" mode, as codes (never text nor audio).

/// Where the current sentence is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TryVoicePhase {
    /// Not in the "try my voice" mode.
    #[default]
    Idle,
    /// Waiting for the user to speak, or recording them ("try my voice").
    Listening,
    /// The translation is coming in: the recording is finished ("try my
    /// voice"), or the user speaks or has just stopped ("speak").
    Translating,
    /// The whole translated sentence plays in the headphones.
    Playing,
}

/// How the last "try my voice" ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TryVoiceOutcome {
    /// None since the mode was last chosen, or stopped before its end.
    #[default]
    None,
    /// The translation was played.
    Played,
    /// The microphone heard no speech.
    NoSpeech,
    /// No translation came.
    NoTranslation,
}

/// State of the "try my voice" mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TryVoiceSnapshot {
    /// Where the current sentence is.
    pub phase: TryVoicePhase,
    /// How the last try ended; the engine is then back in the call mode.
    pub outcome: TryVoiceOutcome,
    /// The sentence went past the length limit and was cut; stays set until
    /// the next sentence starts.
    pub too_long: bool,
    /// Length limit of a sentence, in whole seconds; 0 outside the mode.
    pub max_sentence_secs: u32,
}
