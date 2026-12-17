//! Engine interface used by the desktop shell and the console: commands in,
//! events and snapshots out. Errors are codes, never text.

pub mod api_keys;
pub mod assembly;
pub mod command;
pub mod connection;
pub mod envelope;
pub mod event;
pub mod levels;
pub mod recording;
pub mod reply;
pub mod saved_usage;
pub mod separation;
pub mod snapshot;
pub mod try_voice;
