//! What the shell remembers about recording files while it runs: whether
//! one is being saved, and the file saved last (for "open the folder").
//! Kept in memory only: the folder last used is a setting of the engine.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Saving state shared by the commands.
#[derive(Debug, Default)]
pub struct RecordingFiles {
    saving: AtomicBool,
    last_saved: Mutex<Option<PathBuf>>,
}

/// Held while a recording is being saved; released when dropped.
#[derive(Debug)]
pub struct SavingGuard<'a> {
    files: &'a RecordingFiles,
}

impl Drop for SavingGuard<'_> {
    fn drop(&mut self) {
        self.files.saving.store(false, Ordering::Release);
    }
}

impl RecordingFiles {
    /// Nothing saved yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a save, or `None` while another one runs (a second dialog
    /// would write the same recording twice).
    pub fn begin(&self) -> Option<SavingGuard<'_>> {
        self.saving
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            .then_some(SavingGuard { files: self })
    }

    /// Whether a save is running (its dialog open, or the file being
    /// written).
    pub fn is_saving(&self) -> bool {
        self.saving.load(Ordering::Acquire)
    }

    /// Remembers `file` as the one saved last.
    pub fn saved(&self, file: &Path) {
        *self.lock() = Some(file.to_path_buf());
    }

    /// The file saved last since the application started.
    pub fn last_saved(&self) -> Option<PathBuf> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Option<PathBuf>> {
        // A path is replaced whole: a panic elsewhere cannot leave it torn.
        self.last_saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_save_at_a_time() {
        let files = RecordingFiles::new();
        assert!(!files.is_saving());
        let first = files.begin().expect("free");
        assert!(files.is_saving());
        assert!(files.begin().is_none());
        drop(first);
        assert!(!files.is_saving());
        assert!(files.begin().is_some());
    }

    #[test]
    fn the_last_saved_file_is_remembered() {
        let files = RecordingFiles::new();
        assert_eq!(files.last_saved(), None);
        files.saved(Path::new("a.wav"));
        files.saved(Path::new("b.wav"));
        assert_eq!(files.last_saved(), Some(PathBuf::from("b.wav")));
    }
}
