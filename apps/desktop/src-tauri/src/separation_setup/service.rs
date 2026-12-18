//! The download of the files, once the user asks for it.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use anyvox_separation::install::{InstallError, Watch};

use super::SeparationSetupError;

/// The download, as published to the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetupStatus {
    /// What there is to download, in bytes; `None` when nothing is offered.
    pub download_bytes: Option<u64>,
    /// Percentage there while downloading; `None` otherwise.
    pub progress: Option<u8>,
    /// Why the last download failed.
    pub error: Option<SeparationSetupError>,
}

type Weigh = dyn Fn() -> Option<u64> + Send + Sync;
type Fetch = dyn Fn(&mut dyn Watch) -> Result<(), InstallError> + Send + Sync;

/// Shared by the commands and the downloading thread.
pub struct SeparationSetup {
    download_bytes: Box<Weigh>,
    has_visual_cpp: fn() -> bool,
    fetch: Box<Fetch>,
    on_ready: Box<dyn Fn() + Send + Sync>,
    on_change: Box<dyn Fn(&SetupStatus) + Send + Sync>,
    status: Mutex<SetupStatus>,
    cancelled: AtomicBool,
    /// Whether to turn the option on once its files are there.
    wanted: AtomicBool,
}

impl fmt::Debug for SeparationSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SeparationSetup").finish_non_exhaustive()
    }
}

impl SeparationSetup {
    /// Nothing under way. `download_bytes` tells what is left to download,
    /// `None` when it is not offered; `fetch` puts the files in place, then `on_ready` is
    /// called. `on_change` gets every new status, in order: it runs under the
    /// service's lock and must not call it back.
    pub fn new(
        download_bytes: impl Fn() -> Option<u64> + Send + Sync + 'static,
        has_visual_cpp: fn() -> bool,
        fetch: impl Fn(&mut dyn Watch) -> Result<(), InstallError> + Send + Sync + 'static,
        on_ready: impl Fn() + Send + Sync + 'static,
        on_change: impl Fn(&SetupStatus) + Send + Sync + 'static,
    ) -> Self {
        Self {
            has_visual_cpp,
            fetch: Box::new(fetch),
            on_ready: Box::new(on_ready),
            on_change: Box::new(on_change),
            status: Mutex::new(SetupStatus {
                download_bytes: download_bytes(),
                ..SetupStatus::default()
            }),
            cancelled: AtomicBool::new(false),
            wanted: AtomicBool::new(false),
            download_bytes: Box::new(download_bytes),
        }
    }

    /// The current status.
    pub fn status(&self) -> SetupStatus {
        *self.lock()
    }

    /// Weighs again what is left to download.
    pub fn weigh(&self) {
        let bytes = (self.download_bytes)();
        let mut status = self.lock();
        if status.download_bytes != bytes {
            self.change(&mut status, |status| status.download_bytes = bytes);
        }
    }

    /// Downloads the files on a background thread; the status tells the
    /// rest. Only ever called for a click.
    pub fn install(self: &Arc<Self>) -> Result<(), SeparationSetupError> {
        {
            let mut status = self.lock();
            if status.download_bytes.is_none() {
                return Err(SeparationSetupError::NotOffered);
            }
            if status.progress.is_some() {
                return Err(SeparationSetupError::Busy);
            }
            // Before the download: it would be of no use without them.
            if !(self.has_visual_cpp)() {
                log::info!("separation: Visual C++ libraries missing");
                self.change(&mut status, |status| {
                    status.error = Some(SeparationSetupError::NeedsVisualCpp);
                });
                return Ok(());
            }
            self.cancelled.store(false, Ordering::Release);
            self.wanted.store(true, Ordering::Release);
            self.change(&mut status, |status| {
                status.progress = Some(0);
                status.error = None;
            });
        }
        let service = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("anyvox-separation-setup".to_owned())
            .spawn(move || service.run());
        if spawned.is_err() {
            self.end(Some(SeparationSetupError::Failed));
        }
        Ok(())
    }

    /// Gives up the download under way, if any.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// The other option was turned on meanwhile: the files are still worth
    /// having, but that choice stands.
    pub fn leave_off(&self) {
        self.wanted.store(false, Ordering::Release);
    }

    /// Whether to turn the option on now that its files are there.
    pub fn is_wanted(&self) -> bool {
        self.wanted.load(Ordering::Acquire)
    }

    fn run(&self) {
        log::info!("separation: downloading its files");
        let result = (self.fetch)(&mut Follow(self));
        match result {
            Ok(()) => {
                log::info!("separation: files in place");
                (self.on_ready)();
            }
            Err(error) => log::info!("separation: files not in place ({error:?})"),
        }
        self.end(result.err().and_then(SeparationSetupError::of));
    }

    fn end(&self, error: Option<SeparationSetupError>) {
        // Cut halfway, some of the files may be there already.
        let bytes = (self.download_bytes)();
        self.change(&mut self.lock(), |status| {
            status.download_bytes = bytes;
            status.progress = None;
            status.error = error;
        });
    }

    fn change(&self, status: &mut SetupStatus, edit: impl FnOnce(&mut SetupStatus)) {
        edit(status);
        (self.on_change)(status);
    }

    fn lock(&self) -> MutexGuard<'_, SetupStatus> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The service, as the download sees it.
struct Follow<'a>(&'a SeparationSetup);

impl Watch for Follow<'_> {
    fn progress(&mut self, done: u64, total: u64) {
        let percent = done.saturating_mul(100).checked_div(total).unwrap_or(0);
        let percent = u8::try_from(percent.min(100)).ok();
        let mut status = self.0.lock();
        if status.progress != percent {
            self.0
                .change(&mut status, |status| status.progress = percent);
        }
    }

    fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests;
