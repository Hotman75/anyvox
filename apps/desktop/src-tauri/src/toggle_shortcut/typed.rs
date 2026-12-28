//! The global shortcut that opens or closes the floating typed translation,
//! kept apart from the others so Tauri manages each on its own.

use std::ops::Deref;

use crate::toggle_shortcut::role::ShortcutRole;
use crate::toggle_shortcut::{KeyRegistrar, ToggleShortcut};

/// The typed translation shortcut of the settings, registered.
#[derive(Debug)]
pub struct TypedShortcut(ToggleShortcut);

impl TypedShortcut {
    /// Nothing registered yet.
    pub fn new(registrar: Box<dyn KeyRegistrar>) -> Self {
        Self(ToggleShortcut::with_role(ShortcutRole::Typed, registrar))
    }
}

impl Deref for TypedShortcut {
    type Target = ToggleShortcut;

    fn deref(&self) -> &ToggleShortcut {
        &self.0
    }
}
