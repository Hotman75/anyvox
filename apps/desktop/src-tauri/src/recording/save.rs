//! Saving the stopped recording: borrowed from the engine, written on the
//! caller's thread (never the engine's 10 ms loop), chunk by chunk without
//! a copy, then released only once the file is written. A cancelled or
//! failed save keeps it, so the user can try again or discard it. The
//! engine publishes that a save runs, so the interface waits for it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::reply::Reply;
use anyvox_core::pipeline::recording::RecordedAudio;
use anyvox_recording::{
    OverwritePolicy, RecordingStamp, default_file_name, unique_file_name, write_wav_chunks,
};

use crate::dto::recording::SaveRecordingDto;
use crate::error::ShellError;
use crate::shell::Shell;

/// Extension of the files written.
const EXTENSION: &str = "wav";

/// What the "Save as" dialog proposes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    /// Folder it opens in: the one used last if it still exists, otherwise
    /// the Documents folder; `None` leaves the choice to Windows.
    pub folder: Option<PathBuf>,
    /// Pre-filled name, free in that folder (`Anyvox 13-12 14h05.wav`,
    /// `… (2).wav`).
    pub file_name: String,
}

/// The dialog's proposal from the folder used last and the Documents
/// folder, at local time `stamp`.
pub fn proposal(
    remembered: Option<&Path>,
    documents: Option<&Path>,
    stamp: RecordingStamp,
) -> Proposal {
    let folder = remembered
        .filter(|folder| folder.is_dir())
        .or(documents)
        .map(Path::to_path_buf);
    let file_name = folder.as_deref().map_or_else(
        || default_file_name(stamp),
        |folder| unique_file_name(folder, stamp),
    );
    Proposal { folder, file_name }
}

/// The chosen file with its `.wav` extension. The dialog already asked
/// before replacing the name it returned; a name changed here was not
/// checked, so an existing file of that name is not replaced.
pub fn destination(chosen: PathBuf) -> (PathBuf, OverwritePolicy) {
    let is_wav = chosen
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION));
    if is_wav {
        return (chosen, OverwritePolicy::Replace);
    }
    let mut name = chosen.into_os_string();
    name.push(".");
    name.push(EXTENSION);
    (PathBuf::from(name), OverwritePolicy::Refuse)
}

/// Borrows the stopped recording; `recording_unavailable` when there is
/// none (nothing recorded, or still recording).
pub fn take(shell: &Shell) -> Result<Arc<RecordedAudio>, ShellError> {
    let (reply, answer) = Reply::channel();
    shell.send(EngineCommand::TakeRecording(reply))?;
    // The reply is dropped unanswered only when the engine stopped.
    Ok(answer.recv().map_err(|_| ShellError::EngineStopped)??)
}

/// Writes `audio` at `path` (16-bit mono WAV). Blocking.
pub fn write(
    path: &Path,
    audio: &RecordedAudio,
    policy: OverwritePolicy,
) -> Result<(), ShellError> {
    let chunks: Vec<&[i16]> = audio.chunks().collect();
    write_wav_chunks(path, &chunks, RecordedAudio::SAMPLE_RATE, policy).map_err(|error| {
        // The code only: never the path.
        log::warn!("recording not saved: {}", error.code().as_str());
        ShellError::from(error)
    })
}

/// Saves the stopped recording where `pick` says (the dialog, given the
/// proposal; `None` when the user cancels). Blocking: run it off the
/// engine's and the interface's threads. On success the folder is
/// remembered and the recording released.
pub fn save_recording<P>(
    shell: &Shell,
    documents: Option<PathBuf>,
    stamp: RecordingStamp,
    pick: P,
) -> Result<SaveRecordingDto, ShellError>
where
    P: FnOnce(&Proposal) -> Option<PathBuf>,
{
    let _saving = shell
        .recordings()
        .begin()
        .ok_or(ShellError::RecordingBusy)?;
    let _published = SavingShown::new(shell)?;
    let audio = take(shell)?;
    let remembered = shell.engine().snapshot().settings.recording_folder;
    let proposal = proposal(remembered.as_deref(), documents.as_deref(), stamp);
    let Some(chosen) = pick(&proposal) else {
        return Ok(SaveRecordingDto::Cancelled);
    };
    let (path, policy) = destination(chosen);
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or(ShellError::InvalidArgument)?;
    write(&path, &audio, policy)?;
    shell.recordings().saved(&path);
    // Written: released first, whatever happens to the folder setting.
    if shell
        .send(EngineCommand::DiscardRecordingIf(audio))
        .is_err()
    {
        // The file is saved: the answer stays `Saved`.
        log::warn!("saved recording not released");
    }
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        && shell
            .send(EngineCommand::SetRecordingFolder(Some(
                folder.to_path_buf(),
            )))
            .is_err()
    {
        // The file is saved: only the folder proposed next time is lost.
        log::warn!("recording folder not remembered");
    }
    Ok(SaveRecordingDto::Saved { file_name })
}

/// Tells the engine a save runs while it lives, so every window sees it
/// (`recording.saving`).
struct SavingShown<'a> {
    shell: &'a Shell,
}

impl<'a> SavingShown<'a> {
    fn new(shell: &'a Shell) -> Result<Self, ShellError> {
        shell.send(EngineCommand::SetRecordingSaving(true))?;
        Ok(Self { shell })
    }
}

impl Drop for SavingShown<'_> {
    fn drop(&mut self) {
        // Fails only once the engine stopped: nothing left to show.
        let _ = self.shell.send(EngineCommand::SetRecordingSaving(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const STAMP: RecordingStamp = RecordingStamp {
        day: 13,
        month: 12,
        hour: 14,
        minute: 5,
    };

    fn temp_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("anyvox-save-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_folder_used_last_comes_first() {
        let last = temp_folder("last");
        let documents = temp_folder("documents");
        let p = proposal(Some(&last), Some(&documents), STAMP);
        assert_eq!(p.folder.as_deref(), Some(last.as_path()));
        assert_eq!(p.file_name, "Anyvox 13-12 14h05.wav");
        fs::remove_dir_all(&last).unwrap();
        fs::remove_dir_all(&documents).unwrap();
    }

    #[test]
    fn a_vanished_folder_falls_back_to_documents() {
        let documents = temp_folder("fallback");
        fs::write(documents.join("Anyvox 13-12 14h05.wav"), b"").unwrap();
        let gone = documents.join("gone");
        let p = proposal(Some(&gone), Some(&documents), STAMP);
        assert_eq!(p.folder.as_deref(), Some(documents.as_path()));
        assert_eq!(p.file_name, "Anyvox 13-12 14h05 (2).wav");
        let none = proposal(None, None, STAMP);
        assert_eq!(none.folder, None);
        assert_eq!(none.file_name, "Anyvox 13-12 14h05.wav");
        fs::remove_dir_all(&documents).unwrap();
    }

    #[test]
    fn a_missing_extension_is_added_without_replacing() {
        assert_eq!(
            destination(PathBuf::from("talk.WAV")),
            (PathBuf::from("talk.WAV"), OverwritePolicy::Replace)
        );
        assert_eq!(
            destination(PathBuf::from("talk")),
            (PathBuf::from("talk.wav"), OverwritePolicy::Refuse)
        );
        assert_eq!(
            destination(PathBuf::from("talk.mp3")),
            (PathBuf::from("talk.mp3.wav"), OverwritePolicy::Refuse)
        );
    }
}
