//! State of the "try my voice" mode, as codes (never text nor audio).

/// Where the current sentence is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TryVoicePhase {
    /// Not in the "try my voice" mode.
    #[default]
    Idle,
    /// Waiting for the user to speak.
    Listening,
    /// The user speaks, or has finished and the translation is coming in.
    Translating,
    /// The whole translated sentence plays in the headphones.
    Playing,
}

/// State of the "try my voice" mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TryVoiceSnapshot {
    /// Where the current sentence is.
    pub phase: TryVoicePhase,
    /// The sentence went past the length limit and was cut; stays set until
    /// the next sentence starts.
    pub too_long: bool,
    /// Length limit of a sentence, in whole seconds; 0 outside the mode.
    pub max_sentence_secs: u32,
}
