//! Saving the "speak" recording: the pre-filled name (local time), the
//! folder proposed, the write out of the engine's thread, and the file last
//! saved. Knows no Tauri type: the dialog is a closure, so tests drive it.
//! No path ever reaches the logs, the errors or the interface (only a file
//! or folder name).

pub mod files;
pub mod local_time;
pub mod save;
