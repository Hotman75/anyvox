//! The two ways of giving the people heard voices of their own.

use anyvox_core::api::command::EngineCommand;
use serde::{Deserialize, Serialize};

/// An option that needs files on this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceOption {
    /// Two people speaking at once are told apart.
    SeparateVoices,
    /// Each person keeps a voice of their own.
    VoicePerPerson,
}

impl VoiceOption {
    /// The other one.
    pub const fn other(self) -> Self {
        match self {
            Self::SeparateVoices => Self::VoicePerPerson,
            Self::VoicePerPerson => Self::SeparateVoices,
        }
    }

    /// Asks the engine to turn it on.
    pub const fn turn_on(self) -> EngineCommand {
        match self {
            Self::SeparateVoices => EngineCommand::SetSeparateVoices(true),
            Self::VoicePerPerson => EngineCommand::SetVoicePerPerson(true),
        }
    }
}
