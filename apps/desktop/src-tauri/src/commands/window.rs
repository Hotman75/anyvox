//! Commands about the calling window.

use crate::error::ShellError;
use crate::shell::Shell;

/// Starts or stops level frames for the window labelled `window`.
pub fn set_levels_subscribed(
    shell: &Shell,
    window: &str,
    subscribed: bool,
) -> Result<(), ShellError> {
    if subscribed {
        shell.levels().subscribe(window)
    } else {
        shell.levels().unsubscribe(window)
    }
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::{State, WebviewWindow};

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_levels_subscribed(
        shell: State<'_, Shell>,
        window: WebviewWindow,
        subscribed: bool,
    ) -> Result<(), ShellError> {
        super::set_levels_subscribed(&shell, window.label(), subscribed)
    }
}
