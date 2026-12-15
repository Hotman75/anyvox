//! Global keyboard shortcut that switches translation on or off, whichever
//! application has the keyboard.
//!
//! [`keys`] reads a combination and says which are acceptable, [`service`]
//! keeps the registered one in step with the settings, and
//! [`windows_keys`] registers it with Windows. Handled in Rust only: no
//! webview is granted the plugin.

pub mod keys;
pub mod service;
pub mod windows_keys;

pub use service::{KeyRegistrar, ToggleShortcut};
