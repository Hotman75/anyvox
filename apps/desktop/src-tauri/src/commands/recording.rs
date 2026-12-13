//! The "speak" recording once stopped: save it as a file (native "Save as"
//! dialog opened here, never by the page), discard it, or open the folder
//! of the file saved last. The page never sends nor receives a path.

use std::path::PathBuf;

use anyvox_core::api::command::EngineCommand;

use crate::error::ShellError;
use crate::shell::Shell;

/// Drops the stopped recording (one in progress goes on); refused with
/// `recording_busy` while it is being saved.
pub fn discard_recording(shell: &Shell) -> Result<(), ShellError> {
    if shell.recordings().is_saving() {
        return Err(ShellError::RecordingBusy);
    }
    shell.send(EngineCommand::DiscardRecording)
}

/// What "open the folder" shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderTarget {
    /// The file saved last, selected in its folder.
    File(PathBuf),
    /// The folder used last (after a restart, or once the file is gone).
    Folder(PathBuf),
}

/// The file saved last if it still exists, otherwise the folder used last;
/// `folder_unavailable` when neither does.
pub fn folder_target(shell: &Shell) -> Result<FolderTarget, ShellError> {
    if let Some(file) = shell.recordings().last_saved().filter(|f| f.is_file()) {
        return Ok(FolderTarget::File(file));
    }
    shell
        .engine()
        .snapshot()
        .settings
        .recording_folder
        .filter(|folder| folder.is_dir())
        .map(FolderTarget::Folder)
        .ok_or(ShellError::FolderUnavailable)
}

/// Tauri wrappers.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use tauri::{AppHandle, Manager, State, WebviewWindow};
    use tauri_plugin_dialog::DialogExt;
    use tauri_plugin_opener::OpenerExt;

    use super::FolderTarget;
    use crate::dto::recording::SaveRecordingDto;
    use crate::error::ShellError;
    use crate::recording::{local_time, save};
    use crate::shell::Shell;

    /// Name of the file type in the dialog (a format name, not translated).
    const FILTER_NAME: &str = "WAV";

    /// Opens the "Save as" dialog over the calling window, then writes the
    /// stopped recording where the user chose. Runs on a blocking thread:
    /// the dialog waits for the user, the write for the disk.
    #[tauri::command]
    pub async fn save_recording(
        app: AppHandle,
        window: WebviewWindow,
        shell: State<'_, Shell>,
    ) -> Result<SaveRecordingDto, ShellError> {
        let shell = shell.inner().clone();
        let documents = app.path().document_dir().ok();
        let stamp = local_time::now();
        tauri::async_runtime::spawn_blocking(move || {
            save::save_recording(&shell, documents, stamp, |proposal| {
                let mut dialog = app
                    .dialog()
                    .file()
                    .add_filter(FILTER_NAME, &["wav"])
                    .set_file_name(&proposal.file_name)
                    .set_parent(&window);
                if let Some(folder) = &proposal.folder {
                    dialog = dialog.set_directory(folder);
                }
                dialog
                    .blocking_save_file()
                    .and_then(|chosen| chosen.into_path().ok())
            })
        })
        .await
        // The thread panicked: nothing the user can act on.
        .map_err(|_| ShellError::Engine(ErrorCode::Internal))?
    }

    #[tauri::command]
    pub fn discard_recording(shell: State<'_, Shell>) -> Result<(), ShellError> {
        super::discard_recording(&shell)
    }

    /// Shows the file saved last in Explorer (or the folder used last).
    #[tauri::command]
    pub fn open_recording_folder(
        app: AppHandle,
        shell: State<'_, Shell>,
    ) -> Result<(), ShellError> {
        let opened = match super::folder_target(&shell)? {
            FolderTarget::File(file) => app.opener().reveal_item_in_dir(file),
            FolderTarget::Folder(folder) => app
                .opener()
                .open_path(folder.to_string_lossy(), None::<&str>),
        };
        opened.map_err(|_| {
            // Never the error's text: it holds the path.
            log::warn!("recording folder not opened");
            ShellError::FolderUnavailable
        })
    }
}
