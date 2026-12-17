//! Separation of two people speaking at once, as shown to the user.

/// Why two voices are no longer told apart, although asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeparationFallback {
    /// The computer does not keep up.
    TooSlow,
    /// The translation service refused a second session.
    SecondSessionRefused,
    /// The separator is missing or could not start.
    Unavailable,
}

/// What the separation is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SeparationState {
    /// Not asked for, or nothing is being translated.
    #[default]
    Off,
    /// Getting ready; what is heard is translated whole meanwhile.
    Preparing,
    /// Telling two voices apart.
    On,
    /// Gave up until translation is next switched on: what is heard is
    /// translated whole.
    FellBack(SeparationFallback),
}

/// Separation in the engine's snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SeparationSnapshot {
    /// Whether this computer has what separation needs.
    pub available: bool,
    /// What it is doing.
    pub state: SeparationState,
}
