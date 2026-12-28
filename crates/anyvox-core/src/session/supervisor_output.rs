//! What a [`Supervisor`](crate::session::supervisor::Supervisor) hands to
//! the engine. Its `Debug` shows the length of translated audio and of
//! text, never their content.

use std::fmt;

use crate::api::snapshot::OutputRoute;
use crate::error::ErrorCode;
use crate::metrics::usage::TokenUsage;
use crate::session::close_reason::CloseReason;
use crate::session::state::SessionState;
use crate::text::fragment::TextFragment;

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
    /// A piece of text to show, in order.
    Text(TextFragment),
    /// The session whose translation is played changed (or closed): the
    /// next translated audio starts a new response.
    PlayedSessionChanged,
    /// Tokens reported since the previous usage output.
    Usage(TokenUsage),
    /// A session ended (or failed to open) without Anyvox asking: feeds the
    /// connection quality, never shown as such.
    Closed(CloseReason),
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
            Self::Text(fragment) => f.debug_tuple("Text").field(fragment).finish(),
            Self::PlayedSessionChanged => f.write_str("PlayedSessionChanged"),
            Self::Usage(usage) => f.debug_tuple("Usage").field(usage).finish(),
            Self::Closed(reason) => f.debug_tuple("Closed").field(reason).finish(),
        }
    }
}
