//! Global keyboard shortcuts that switch translation on or off, and pause or
//! resume it, whichever application has the keyboard.
//!
//! [`keys`] reads a combination and says which are acceptable, [`role`]
//! tells the two shortcuts apart, [`service`] keeps the registered one in
//! step with the settings, [`pause`] holds the pause one for Tauri, and
//! [`windows_keys`] registers them with Windows. Handled in Rust only: no
//! webview is granted the plugin.

pub mod keys;
pub mod pause;
pub mod role;
pub mod service;
pub mod windows_keys;

pub use pause::PauseShortcut;
pub use role::ShortcutRole;
pub use service::{KeyRegistrar, ToggleShortcut};
