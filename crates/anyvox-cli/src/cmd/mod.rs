//! One module per command.

pub mod devices;
pub mod run;
pub mod speech;

/// Error of a command, shown to the user (never audio, text or keys).
pub type CommandError = Box<dyn std::error::Error>;
