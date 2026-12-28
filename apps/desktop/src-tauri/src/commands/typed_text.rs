//! Translation of what the user types.

/// Tauri wrapper, on a blocking thread: it waits for the service.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use tauri::State;

    use crate::dto::typed_translation::TypedTranslationDto;
    use crate::error::ShellError;
    use crate::shell::Shell;
    use crate::typed_text::TypedTexts;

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
}
