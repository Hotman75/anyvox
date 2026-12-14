//! Which captured audio the uplink lets through to the send queue.

/// Whether the uplink sends only speech (and its tail) or everything.
///
/// The service translates only while it receives audio: a stream cut in a
/// pause of the speaker loses the end of the translation. Listening to an
/// application (a video, a talk) has long pauses inside the same speech,
/// so it sends everything; a call or a speech keeps the speech gate, so
/// silence between phrases is not billed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SendGating {
    /// Speech, its pre-roll and its tail pass; silence outside them only
    /// feeds the pre-roll.
    #[default]
    Speech,
    /// Every captured block passes while a session takes or holds the
    /// audio; the session state machine decides when the stream ends. While
    /// the route discards, the pre-roll is fed as with [`SendGating::Speech`].
    Continuous,
}
