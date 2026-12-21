//! The global shortcut that pauses or resumes translation, kept apart from
//! the one that switches it so Tauri manages each on its own.

use std::ops::Deref;

use crate::toggle_shortcut::role::ShortcutRole;
use crate::toggle_shortcut::{KeyRegistrar, ToggleShortcut};

/// The pause shortcut of the settings, registered.
#[derive(Debug)]
pub struct PauseShortcut(ToggleShortcut);

impl PauseShortcut {
    /// Nothing registered yet.
    pub fn new(registrar: Box<dyn KeyRegistrar>) -> Self {
        Self(ToggleShortcut::with_role(ShortcutRole::Pause, registrar))
    }
}

impl Deref for PauseShortcut {
    type Target = ToggleShortcut;

    fn deref(&self) -> &ToggleShortcut {
        &self.0
    }
}
