//! Global shortcut that switches translation: change, state, and pause while
//! the user presses a new one.

use crate::error::ShellError;
use crate::shell::Shell;
use crate::toggle_shortcut::ToggleShortcut;

/// Changes the global shortcut that switches translation; `None`: no
/// shortcut. When it is refused the previous one stays.
pub fn set_toggle_shortcut(
    shell: &Shell,
    keys: &ToggleShortcut,
    shortcut: Option<&str>,
) -> Result<(), ShellError> {
    keys.set(shell, shortcut)
}

/// Why the saved shortcut does not work; `None` when it does.
pub fn toggle_shortcut_problem(keys: &ToggleShortcut) -> Option<ShellError> {
    keys.problem()
}

/// Releases the shortcut while a new one is being pressed, or takes it back.
/// `window_open` tells whether the window capturing it still exists: one
/// closed just before the release has already taken the shortcut back, in
/// vain, and nothing would do it again.
pub fn suspend_toggle_shortcut(
    keys: &ToggleShortcut,
    suspended: bool,
    window_open: impl FnOnce() -> bool,
) {
    if suspended {
        keys.suspend();
        if !window_open() {
            keys.resume();
        }
    } else {
        keys.resume();
    }
}

/// Tauri wrappers. Async on purpose: registering waits for the main thread,
/// where synchronous commands run.
pub mod ipc {
    use tauri::{AppHandle, Manager, State};

    use crate::error::ShellError;
    use crate::settings_window::SETTINGS;
    use crate::shell::Shell;
    use crate::toggle_shortcut::ToggleShortcut;

    #[tauri::command]
    pub async fn set_toggle_shortcut(
        shell: State<'_, Shell>,
        keys: State<'_, ToggleShortcut>,
        shortcut: Option<String>,
    ) -> Result<(), ShellError> {
        super::set_toggle_shortcut(&shell, &keys, shortcut.as_deref())
    }

    #[tauri::command]
    pub async fn toggle_shortcut_problem(
        keys: State<'_, ToggleShortcut>,
    ) -> Result<Option<ShellError>, ShellError> {
        Ok(super::toggle_shortcut_problem(&keys))
    }

    #[tauri::command]
    pub async fn suspend_toggle_shortcut(
        app: AppHandle,
        keys: State<'_, ToggleShortcut>,
        suspended: bool,
    ) -> Result<(), ShellError> {
        super::suspend_toggle_shortcut(&keys, suspended, || {
            app.get_webview_window(SETTINGS).is_some()
        });
        Ok(())
    }
}
