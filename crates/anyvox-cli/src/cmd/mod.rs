//! One module per command.

pub mod apps;
pub mod capture_app;
pub mod check_model;
pub mod devices;
pub mod listen;
pub mod restore_volumes;
pub mod run;
pub mod speak;
pub mod speech;
pub mod two_way;
pub mod word_loss;

/// Error of a command, shown to the user (never audio, text or keys).
pub type CommandError = Box<dyn std::error::Error>;
