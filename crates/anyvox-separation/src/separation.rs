//! The engine's port: opens a separator when the files are there.

use std::path::PathBuf;

use anyvox_core::ports::separator::{VoiceSeparation, VoiceSeparator};

use crate::files::SeparationFiles;
use crate::model::OnnxModel;
use crate::worker::WorkerSeparator;

/// Separation with the files of a folder.
#[derive(Clone, Debug)]
pub struct LocalSeparation {
    files: SeparationFiles,
    available: bool,
}

impl LocalSeparation {
    /// Looks once for the files in `folder`: put there later, they count
    /// from the next start.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        let files = SeparationFiles::new(folder);
        Self {
            available: files.are_present(),
            files,
        }
    }
}

impl VoiceSeparation for LocalSeparation {
    fn is_available(&self) -> bool {
        self.available
    }

    fn open(&self) -> Option<Box<dyn VoiceSeparator>> {
        if !self.available {
            return None;
        }
        let files = self.files.clone();
        let separator = WorkerSeparator::spawn(move || OnnxModel::load(&files))
            .inspect_err(|_| log::warn!("separation: no thread"))
            .ok()?;
        Some(Box::new(separator))
    }
}
