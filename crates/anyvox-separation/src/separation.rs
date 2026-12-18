//! The engine's port: opens a separator when the files are there.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyvox_core::ports::separator::{VoiceSeparation, VoiceSeparator};

use crate::files::{Need, SeparationFiles};
use crate::model::OnnxModel;
use crate::worker::WorkerSeparator;

/// Separation with the files of a folder. Its clones share what is known of
/// them.
#[derive(Clone, Debug)]
pub struct LocalSeparation {
    files: SeparationFiles,
    available: Arc<AtomicBool>,
}

impl LocalSeparation {
    /// Looks once for the files in `folder`: put there later, they count
    /// from the next start, or from [`LocalSeparation::refresh`].
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        let files = SeparationFiles::new(folder, Need::Separation);
        Self {
            available: Arc::new(AtomicBool::new(files.are_present())),
            files,
        }
    }

    /// The files it uses.
    pub fn files(&self) -> &SeparationFiles {
        &self.files
    }

    /// Looks for the files again.
    pub fn refresh(&self) {
        self.available
            .store(self.files.are_present(), Ordering::Release);
    }

    /// After a failure: files changed or cut are as good as missing, so
    /// that they can be downloaded again.
    fn recheck(&self) {
        if self.files.runtime().is_err() || self.files.model().is_err() {
            self.available.store(false, Ordering::Release);
        }
    }
}

impl VoiceSeparation for LocalSeparation {
    fn is_available(&self) -> bool {
        self.available.load(Ordering::Acquire)
    }

    fn open(&self) -> Option<Box<dyn VoiceSeparator>> {
        if !self.is_available() {
            return None;
        }
        let this = self.clone();
        let separator = WorkerSeparator::spawn(move || {
            OnnxModel::load(&this.files).inspect_err(|_| this.recheck())
        })
        .inspect_err(|_| log::warn!("separation: no thread"))
        .ok()?;
        Some(Box::new(separator))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};
    use std::{fs, thread};

    use anyvox_core::ports::separator::SeparatorState;

    use super::*;

    #[test]
    fn files_put_there_later_count_once_looked_for_again() {
        let folder = tempfile::tempdir().unwrap();
        let separation_files = SeparationFiles::new(folder.path(), Need::Separation);
        let separation = LocalSeparation::new(folder.path());
        let engine_side = separation.clone();
        for pinned in separation_files.pinned() {
            fs::write(folder.path().join(&pinned.file), "x").unwrap();
        }
        assert!(!engine_side.is_available());
        separation.refresh();
        assert!(engine_side.is_available());
    }

    #[test]
    fn files_found_changed_count_as_missing() {
        let folder = tempfile::tempdir().unwrap();
        let separation_files = SeparationFiles::new(folder.path(), Need::Separation);
        for pinned in separation_files.pinned() {
            fs::write(folder.path().join(&pinned.file), "x").unwrap();
        }
        let separation = LocalSeparation::new(folder.path());
        let separator = separation.open().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while separator.state() == SeparatorState::Preparing && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(separator.state(), SeparatorState::Failed);
        assert!(!separation.is_available());
    }
}
