//! Mode the application starts in, chosen in the settings.

use crate::config::mode::Mode;

/// Mode at start-up: any mode but "try my voice", which translates without
/// waiting for the switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StartMode {
    /// Translation during a call.
    #[default]
    Call,
    /// Translation of an application's sound.
    Listen,
    /// Translation of the user's voice for an audience.
    Speak,
}

impl From<StartMode> for Mode {
    fn from(mode: StartMode) -> Self {
        match mode {
            StartMode::Call => Self::Call,
            StartMode::Listen => Self::Listen,
            StartMode::Speak => Self::Speak,
        }
    }
}
