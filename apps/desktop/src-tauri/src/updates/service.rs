//! The update offered to the user, and its installation once accepted.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::updates::UpdateError;
use crate::updates::source::{Offer, UpdateSource};

/// Where the update stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateStage {
    /// Nothing newer known.
    #[default]
    None,
    /// Waiting for the user's choice.
    Available,
    /// Being downloaded.
    Downloading,
    /// Verified, the installer is starting: the application is about to close.
    Installing,
}

/// The update, as published to the interface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateStatus {
    /// Whether this copy can be updated (put there by the installer).
    pub supported: bool,
    /// Where it stands.
    pub stage: UpdateStage,
    /// Version offered; `None` without an offer.
    pub version: Option<String>,
    /// Percentage downloaded; `None` when unknown or not downloading.
    pub progress: Option<u8>,
    /// Put off by the user until the next start, or a newer version.
    pub postponed: bool,
    /// Why the last installation failed.
    pub error: Option<UpdateError>,
}

impl UpdateStatus {
    fn is_busy(&self) -> bool {
        matches!(
            self.stage,
            UpdateStage::Downloading | UpdateStage::Installing
        )
    }
}

#[derive(Default)]
struct Current {
    status: UpdateStatus,
    offer: Option<Arc<dyn Offer>>,
}

/// Shared by the commands, the schedule and the installing thread.
pub struct UpdateService {
    source: Box<dyn UpdateSource>,
    blocked: Box<dyn Fn() -> bool + Send + Sync>,
    on_change: Box<dyn Fn(&UpdateStatus) + Send + Sync>,
    current: Mutex<Current>,
}

impl fmt::Debug for UpdateService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateService").finish_non_exhaustive()
    }
}

impl UpdateService {
    /// Nothing offered yet. `blocked` tells whether the application cannot
    /// be closed now; `on_change` gets every new status, in order: it runs
    /// under the service's lock and must not call it back.
    pub fn new(
        supported: bool,
        source: impl UpdateSource + 'static,
        blocked: impl Fn() -> bool + Send + Sync + 'static,
        on_change: impl Fn(&UpdateStatus) + Send + Sync + 'static,
    ) -> Self {
        Self {
            source: Box::new(source),
            blocked: Box::new(blocked),
            on_change: Box::new(on_change),
            current: Mutex::new(Current {
                status: UpdateStatus {
                    supported,
                    ..UpdateStatus::default()
                },
                offer: None,
            }),
        }
    }

    /// The current status.
    pub fn status(&self) -> UpdateStatus {
        self.lock().status.clone()
    }

    /// Looks for an update and offers it. A failure keeps what was offered.
    /// Blocks on the network.
    pub fn check(&self) -> Result<(), UpdateError> {
        if self.lock().status.is_busy() {
            return Err(UpdateError::Busy);
        }
        let found = self.source.check().inspect_err(|error| {
            log::info!("updates: not looked up ({})", error.code());
        })?;
        let mut current = self.lock();
        // The user accepted the former offer meanwhile.
        if current.status.is_busy() {
            return Err(UpdateError::Busy);
        }
        let version = found.as_ref().map(|offer| offer.version().to_owned());
        current.offer = found;
        if version == current.status.version {
            return Ok(());
        }
        if let Some(version) = &version {
            log::info!("updates: {version} available");
        }
        self.change(&mut current, |status| {
            status.stage = if version.is_some() {
                UpdateStage::Available
            } else {
                UpdateStage::None
            };
            status.version = version;
            status.postponed = false;
            status.error = None;
        });
        Ok(())
    }

    /// Puts the offer off until the next start, or a newer version.
    pub fn postpone(&self) {
        let mut current = self.lock();
        if current.status.stage == UpdateStage::Available {
            self.change(&mut current, |status| status.postponed = true);
        }
    }

    /// Downloads, verifies and installs the update offered, on a background
    /// thread; the status tells the rest. Only ever called for a click.
    pub fn install(self: &Arc<Self>) -> Result<(), UpdateError> {
        let offer = {
            let mut current = self.lock();
            if current.status.is_busy() {
                return Err(UpdateError::Busy);
            }
            let offer = current.offer.clone().ok_or(UpdateError::NoOffer)?;
            if (self.blocked)() {
                return Err(UpdateError::Blocked);
            }
            self.change(&mut current, |status| {
                status.stage = UpdateStage::Downloading;
                status.progress = None;
                status.postponed = false;
                status.error = None;
            });
            offer
        };
        let service = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("anyvox-update-install".to_owned())
            .spawn(move || {
                if let Err(error) = service.run(offer.as_ref()) {
                    service.give_up(error);
                }
            });
        if spawned.is_err() {
            self.give_up(UpdateError::Failed);
            return Err(UpdateError::Failed);
        }
        Ok(())
    }

    fn run(&self, offer: &dyn Offer) -> Result<(), UpdateError> {
        log::info!("updates: downloading {}", offer.version());
        let installer = offer.download(&mut |received, total| {
            let percent = total.and_then(|total| percent(received, total));
            let mut current = self.lock();
            if current.status.progress != percent {
                self.change(&mut current, |status| status.progress = percent);
            }
        })?;
        // Published before the guard is read: from then on nothing new starts.
        self.change(&mut self.lock(), |status| {
            status.stage = UpdateStage::Installing;
            status.progress = None;
        });
        // Started during the download: the user tries again afterwards.
        if (self.blocked)() {
            return Err(UpdateError::Blocked);
        }
        log::info!("updates: installing {}", offer.version());
        offer.install(installer)
    }

    /// Back to the offer, with the reason.
    fn give_up(&self, error: UpdateError) {
        log::warn!("updates: not installed ({})", error.code());
        self.change(&mut self.lock(), |status| {
            status.stage = UpdateStage::Available;
            status.progress = None;
            status.error = Some(error);
        });
    }

    fn change(&self, current: &mut Current, edit: impl FnOnce(&mut UpdateStatus)) {
        edit(&mut current.status);
        (self.on_change)(&current.status);
    }

    fn lock(&self) -> MutexGuard<'_, Current> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `received` out of `total`, or `None` for an empty total.
fn percent(received: u64, total: u64) -> Option<u8> {
    let percent = received.saturating_mul(100).checked_div(total)?;
    u8::try_from(percent.min(100)).ok()
}

#[cfg(test)]
mod tests;
