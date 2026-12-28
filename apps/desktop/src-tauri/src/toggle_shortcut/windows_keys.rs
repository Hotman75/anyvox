//! Registers the shortcut with Windows through Tauri's plugin.

use std::fmt;

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Error, GlobalShortcutExt, Shortcut as Keys, ShortcutState};

use crate::error::ShellError;
use crate::outside_toggle;
use crate::toggle_shortcut::KeyRegistrar;
use crate::typed_window;

/// How the plugin starts the message of a combination another application
/// (or Windows) holds. It gives no code to tell it from other failures.
const ALREADY_REGISTERED: &str = "HotKey already registered";

/// [`KeyRegistrar`] on Windows' global hotkeys. Every call waits for the
/// main thread.
pub struct WindowsKeys {
    app: AppHandle,
    /// What a press does.
    pressed: fn(&AppHandle),
}

impl WindowsKeys {
    /// Registers for `app` the shortcut that switches translation.
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            pressed: outside_toggle::toggle,
        }
    }

    /// Registers for `app` the shortcut that pauses or resumes translation.
    pub fn for_pause(app: AppHandle) -> Self {
        Self {
            app,
            pressed: outside_toggle::toggle_pause,
        }
    }

    /// Registers for `app` the shortcut that opens or closes the floating
    /// typed translation.
    pub fn for_typed(app: AppHandle) -> Self {
        Self {
            app,
            pressed: typed_window::shortcut_pressed,
        }
    }
}

impl fmt::Debug for WindowsKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowsKeys").finish_non_exhaustive()
    }
}

impl KeyRegistrar for WindowsKeys {
    fn register(&self, keys: Keys) -> Result<(), ShellError> {
        let pressed = self.pressed;
        self.app
            .global_shortcut()
            .on_shortcut(keys, move |app, _, event| {
                // Pressed comes once however long the keys are held
                // (registered without repetition); Released follows.
                if event.state() == ShortcutState::Pressed {
                    pressed(app);
                }
            })
            .map_err(|error| refusal(&error))
    }

    fn unregister(&self, keys: Keys) {
        if self.app.global_shortcut().unregister(keys).is_err() {
            log::warn!("global shortcut not released");
        }
    }
}

fn refusal(error: &Error) -> ShellError {
    match error {
        Error::GlobalHotkey(message) if message.starts_with(ALREADY_REGISTERED) => {
            ShellError::ShortcutTaken
        }
        _ => ShellError::ShortcutUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combination_held_elsewhere_is_told_apart() {
        let error = |text: &str| Error::GlobalHotkey(text.to_owned());
        assert_eq!(
            refusal(&error("HotKey already registered: HotKey { .. }")),
            ShellError::ShortcutTaken
        );
        assert_eq!(
            refusal(&error("Access is denied. (os error 5)")),
            ShellError::ShortcutUnavailable
        );
    }
}
