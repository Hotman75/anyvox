//! Translation of what the user types, and its floating window.

use anyvox_core::api::command::EngineCommand;

use crate::error::ShellError;
use crate::shell::Shell;

/// Keeps the floating window above the others, or lets it go behind.
pub fn set_typed_pinned(shell: &Shell, pinned: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetTypedPinned(pinned))
}

/// Tauri wrapper, on a blocking thread: it waits for the service.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use tauri::{AppHandle, State};

    use crate::dto::typed_translation::TypedTranslationDto;
    use crate::error::ShellError;
    use crate::shell::Shell;
    use crate::typed_text::TypedTexts;
    use crate::typed_window;

    #[tauri::command]
    pub async fn translate_typed_text(
        shell: State<'_, Shell>,
        texts: State<'_, TypedTexts>,
        text: String,
    ) -> Result<TypedTranslationDto, ShellError> {
        let (shell, texts) = (shell.inner().clone(), texts.inner().clone());
        tauri::async_runtime::spawn_blocking(move || texts.translate(&shell, &text))
            .await
            // The thread panicked: nothing the user can act on.
            .map_err(|_| ShellError::Engine(ErrorCode::Internal))?
    }

    #[tauri::command]
    pub fn set_typed_pinned(shell: State<'_, Shell>, pinned: bool) -> Result<(), ShellError> {
        super::set_typed_pinned(&shell, pinned)
    }

    /// Opens the floating window, or closes it.
    #[tauri::command]
    pub fn toggle_typed_window(app: AppHandle) {
        typed_window::toggle(&app);
    }

    #[tauri::command]
    pub fn close_typed_window(app: AppHandle) {
        typed_window::close_later(&app);
    }

    #[tauri::command]
    pub fn typed_window_open(app: AppHandle) -> bool {
        typed_window::is_open(&app)
    }
}
