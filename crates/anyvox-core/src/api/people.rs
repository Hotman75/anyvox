//! A voice for each person heard, as shown to the user.

/// Why people are no longer told apart, although asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PeopleFallback {
    /// The computer does not keep up.
    TooSlow,
    /// The translation service refused one more session.
    SessionRefused,
    /// What it needs is missing or could not start.
    Unavailable,
}

/// What telling people apart is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PeopleState {
    /// Not asked for, or nothing is being translated.
    #[default]
    Off,
    /// Getting ready: what is said waits, then everyone has the same voice
    /// if it takes long.
    Preparing,
    /// Giving each person a voice of their own.
    On,
    /// Gave up until translation is next switched on: everyone has the
    /// same voice.
    FellBack(PeopleFallback),
}

/// A voice for each person, in the engine's snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PeopleSnapshot {
    /// Whether this computer has what it needs.
    pub available: bool,
    /// What it is doing.
    pub state: PeopleState,
}
