//! What a [`Supervisor`](crate::session::supervisor::Supervisor) hands to
//! the engine. Its `Debug` shows the length of translated audio, never the
//! samples.

use std::fmt;

use crate::api::snapshot::OutputRoute;
use crate::error::ErrorCode;
use crate::metrics::usage::TokenUsage;
use crate::session::state::SessionState;

/// Something the engine has to pass on (interface, playback, usage).
#[derive(Clone, PartialEq, Eq)]
pub enum SupervisorOutput {
    /// The direction's state changed.
    StateChanged(SessionState),
    /// What the direction plays out changed.
    OutputChanged(OutputRoute),
    /// An error to show.
    Error(ErrorCode),
    /// Translated audio to play, PCM16 mono at 24 kHz, in playing order.
    Translated(Vec<i16>),
    /// Tokens reported since the previous usage output.
    Usage(TokenUsage),
}

impl fmt::Debug for SupervisorOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StateChanged(state) => f.debug_tuple("StateChanged").field(state).finish(),
            Self::OutputChanged(route) => f.debug_tuple("OutputChanged").field(route).finish(),
            Self::Error(code) => f.debug_tuple("Error").field(code).finish(),
            Self::Translated(samples) => f
                .debug_struct("Translated")
                .field("samples", &samples.len())
                .finish(),
            Self::Usage(usage) => f.debug_tuple("Usage").field(usage).finish(),
        }
    }
}
