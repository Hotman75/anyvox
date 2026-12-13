//! What the engine is used for. One mode at a time: switching stops the
//! previous one.

/// Use of the engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Translation during a call: the user's voice goes to the virtual
    /// microphone, under the global switch.
    #[default]
    Call,
    /// "Try my voice": each sentence is translated, kept in memory and
    /// played back in the headphones once the sentence is over. No call,
    /// nothing on the virtual microphone, nothing written to disk.
    TryVoice,
    /// "Listen": an application's sound (a video, a game) is translated
    /// into the user's language and played in the headphones, under the
    /// global switch. Nothing goes to the virtual microphone; the
    /// application's own sound is lowered while the translation plays.
    Listen,
    /// "Speak": the user's voice is translated for an audience, played on
    /// a device (continuously or sentence by sentence) or kept in memory
    /// until saved as a file, under the global switch. Nothing goes to the
    /// virtual microphone and the original voice is never played.
    Speak,
}
