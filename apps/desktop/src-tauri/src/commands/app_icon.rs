//! Icon of an application offered for translation. The page names an
//! application, whose identifier is a path: only those the engine offers (or
//! saved) are read. This keeps stray paths out; it is no barrier against a
//! compromised page, which can also save the choice of an application. All
//! such a page would get is the icon of a file.

use crate::shell::Shell;

/// Whether `id` is an application playing sound, or a saved choice.
pub fn is_offered(shell: &Shell, id: &str) -> bool {
    let snapshot = shell.engine().snapshot();
    let saved = [&snapshot.settings.call_app, &snapshot.settings.listen_app];
    snapshot
        .devices
        .apps
        .iter()
        .any(|app| app.id.as_str() == id)
        || saved.into_iter().flatten().any(|app| app.as_str() == id)
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    /// PNG data address of the application's icon; `null` when it has none.
    /// Reads the disk, so it runs on a blocking thread.
    #[tauri::command]
    pub async fn app_icon(
        shell: State<'_, Shell>,
        id: String,
    ) -> Result<Option<String>, ShellError> {
        if !super::is_offered(&shell, &id) {
            return Ok(None);
        }
        let icon =
            tauri::async_runtime::spawn_blocking(move || crate::app_icon::app_icon(&id)).await;
        // The thread panicked: shown as an application without an icon.
        Ok(icon.unwrap_or(None))
    }
}
