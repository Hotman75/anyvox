//! Global keyboard shortcuts that switch translation on or off, pause or
//! resume it, and open or close the floating typed translation, whichever
//! application has the keyboard.
//!
//! [`keys`] reads a combination and says which are acceptable, [`role`]
//! tells the shortcuts apart, [`service`] keeps the registered one in
//! step with the settings, [`pause`] and [`typed`] hold two of them for
//! Tauri, and [`windows_keys`] registers them with Windows. Handled in Rust only: no
//! webview is granted the plugin.

pub mod keys;
pub mod pause;
pub mod role;
pub mod service;
pub mod typed;
pub mod windows_keys;

pub use pause::PauseShortcut;
pub use role::ShortcutRole;
pub use service::{KeyRegistrar, ToggleShortcut};
pub use typed::TypedShortcut;
