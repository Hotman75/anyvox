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
}
