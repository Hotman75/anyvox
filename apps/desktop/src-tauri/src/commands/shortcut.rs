//! Global shortcuts that switch translation, pause it, and open the floating
//! typed translation: change, state, and release while the user presses a new
//! one.

use crate::error::ShellError;
use crate::shell::Shell;
use crate::toggle_shortcut::{PauseShortcut, ToggleShortcut, TypedShortcut};

/// Changes the global shortcut that switches translation; `None`: no
/// shortcut. When it is refused the previous one stays.
pub fn set_toggle_shortcut(
    shell: &Shell,
    keys: &ToggleShortcut,
    shortcut: Option<&str>,
) -> Result<(), ShellError> {
    keys.set(shell, shortcut)
}

/// Why the saved shortcut does not work; `None` when it does. One left aside
/// for its keys is first taken again, if they are free now.
pub fn toggle_shortcut_problem(shell: &Shell, keys: &ToggleShortcut) -> Option<ShellError> {
    keys.retry_duplicate(shell);
    keys.problem()
}

/// Changes the global shortcut that pauses or resumes translation; `None`:
/// no shortcut. Refused like the other one, and when it uses the keys of
/// the shortcut that switches translation; the previous one stays.
pub fn set_pause_shortcut(
    shell: &Shell,
    keys: &PauseShortcut,
    shortcut: Option<&str>,
) -> Result<(), ShellError> {
    keys.set(shell, shortcut)
}

/// Why the saved pause shortcut does not work; `None` when it does.
pub fn pause_shortcut_problem(shell: &Shell, keys: &PauseShortcut) -> Option<ShellError> {
    keys.retry_duplicate(shell);
    keys.problem()
}

/// Changes the global shortcut that opens or closes the floating typed
/// translation; `None`: no shortcut. Refused like the others; the previous
/// one stays.
pub fn set_typed_shortcut(
    shell: &Shell,
    keys: &TypedShortcut,
    shortcut: Option<&str>,
) -> Result<(), ShellError> {
    keys.set(shell, shortcut)
}

/// Why the saved typed translation shortcut does not work; `None` when it
/// does.
pub fn typed_shortcut_problem(shell: &Shell, keys: &TypedShortcut) -> Option<ShellError> {
    keys.retry_duplicate(shell);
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
    use crate::shell::Shell;
    use crate::toggle_shortcut::{PauseShortcut, ToggleShortcut, TypedShortcut};
    use crate::window::MAIN;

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
        shell: State<'_, Shell>,
        keys: State<'_, ToggleShortcut>,
    ) -> Result<Option<ShellError>, ShellError> {
        Ok(super::toggle_shortcut_problem(&shell, &keys))
    }

    #[tauri::command]
    pub async fn set_pause_shortcut(
        shell: State<'_, Shell>,
        keys: State<'_, PauseShortcut>,
        shortcut: Option<String>,
    ) -> Result<(), ShellError> {
        super::set_pause_shortcut(&shell, &keys, shortcut.as_deref())
    }

    #[tauri::command]
    pub async fn pause_shortcut_problem(
        shell: State<'_, Shell>,
        keys: State<'_, PauseShortcut>,
    ) -> Result<Option<ShellError>, ShellError> {
        Ok(super::pause_shortcut_problem(&shell, &keys))
    }

    #[tauri::command]
    pub async fn set_typed_shortcut(
        shell: State<'_, Shell>,
        keys: State<'_, TypedShortcut>,
        shortcut: Option<String>,
    ) -> Result<(), ShellError> {
        super::set_typed_shortcut(&shell, &keys, shortcut.as_deref())
    }

    #[tauri::command]
    pub async fn typed_shortcut_problem(
        shell: State<'_, Shell>,
        keys: State<'_, TypedShortcut>,
    ) -> Result<Option<ShellError>, ShellError> {
        Ok(super::typed_shortcut_problem(&shell, &keys))
    }

    /// Releases every shortcut, whichever is being pressed anew: any
    /// one pressed then would act instead of being read.
    #[tauri::command]
    pub async fn suspend_toggle_shortcut(
        app: AppHandle,
        keys: State<'_, ToggleShortcut>,
        pause: State<'_, PauseShortcut>,
        typed: State<'_, TypedShortcut>,
        suspended: bool,
    ) -> Result<(), ShellError> {
        let window_open = || app.get_webview_window(MAIN).is_some();
        super::suspend_toggle_shortcut(&keys, suspended, window_open);
        super::suspend_toggle_shortcut(&pause, suspended, window_open);
        super::suspend_toggle_shortcut(&typed, suspended, window_open);
        Ok(())
    }
}
