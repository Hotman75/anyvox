//! The engine's port: opens a printer, on a thread of its own, when the
//! files are there.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::ports::separator::SeparatorState;
use anyvox_core::ports::voice_print::{VoicePrint, VoicePrinter, VoicePrints};

use crate::files::{Need, SeparationFiles};
use crate::model_thread::ModelThread;
use crate::speakers::print_model::OnnxPrintModel;
use crate::speakers::stream::PrintStream;

/// Voice prints with the files of a folder. Its clones share what is known
/// of them.
#[derive(Clone, Debug)]
pub struct LocalVoicePrints {
    files: SeparationFiles,
    available: Arc<AtomicBool>,
}

impl LocalVoicePrints {
    /// Looks once for the files in `folder`: put there later, they count
    /// from the next start, or from [`LocalVoicePrints::refresh`].
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        let files = SeparationFiles::new(folder, Need::Prints);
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

impl VoicePrints for LocalVoicePrints {
    fn is_available(&self) -> bool {
        self.available.load(Ordering::Acquire)
    }

    fn open(&self) -> Option<Box<dyn VoicePrinter>> {
        if !self.is_available() {
            return None;
        }
        let this = self.clone();
        let thread = ModelThread::spawn(
            move || OnnxPrintModel::load(&this.files).inspect_err(|_| this.recheck()),
            |model, blocks, ready| {
                let mut stream = PrintStream::new(model);
                for block in blocks {
                    let Ok(print) = stream.push(&block) else {
                        return;
                    };
                    if print.is_some_and(|print| ready.send(print).is_err()) {
                        return;
                    }
                }
            },
        )
        .inspect_err(|_| log::warn!("separation: no thread"))
        .ok()?;
        Some(Box::new(WorkerPrinter(thread)))
    }
}

/// A printer at work on its thread, which ends once this is dropped.
#[derive(Debug)]
struct WorkerPrinter(ModelThread<VoicePrint>);

impl VoicePrinter for WorkerPrinter {
    fn state(&self) -> SeparatorState {
        self.0.state()
    }

    fn push(&mut self, block: &AudioBlock) {
        self.0.push(block);
    }

    fn take(&mut self) -> Option<VoicePrint> {
        self.0.take()
    }
}
