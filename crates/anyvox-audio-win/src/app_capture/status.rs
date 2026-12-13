//! State of an application capture shared between its thread and its
//! owner, without locks on the audio path.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use anyvox_core::ports::notify::Notify;

use crate::health::SharedHealth;

/// What the owner of an [`AppCapture`](super::AppCapture) can see of the
/// application.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct AppCaptureStatus {
    /// A process of the application is being captured. `false` while the
    /// application is closed and the capture waits for it to come back.
    pub attached: bool,
    /// The captured audio has been silent for a while (the application is
    /// quiet, muted, or gone).
    pub silent: bool,
    /// How many times the capture attached again after the application
    /// restarted (or after a capture failure).
    pub reattachments: u32,
}

/// State shared with the capture thread.
#[derive(Debug)]
pub(crate) struct AppCaptureShared {
    pub(crate) health: SharedHealth,
    /// Replaced by the owner; the audio thread only tries the lock and skips
    /// a wake-up rather than wait.
    pub(crate) notify: Mutex<Option<Notify>>,
    attached: AtomicBool,
    silent: AtomicBool,
    reattachments: AtomicU32,
}

impl Default for AppCaptureShared {
    fn default() -> Self {
        Self {
            health: SharedHealth::default(),
            notify: Mutex::new(None),
            attached: AtomicBool::new(false),
            silent: AtomicBool::new(true),
            reattachments: AtomicU32::new(0),
        }
    }
}

impl AppCaptureShared {
    pub(crate) fn set_attached(&self, attached: bool) {
        self.attached.store(attached, Ordering::Release);
    }

    pub(crate) fn set_silent(&self, silent: bool) {
        self.silent.store(silent, Ordering::Release);
    }

    pub(crate) fn count_reattachment(&self) {
        self.reattachments.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn status(&self) -> AppCaptureStatus {
        AppCaptureStatus {
            attached: self.attached.load(Ordering::Acquire),
            silent: self.silent.load(Ordering::Acquire),
            reattachments: self.reattachments.load(Ordering::Acquire),
        }
    }

    /// Wakes the owner. The callback is cloned under the lock and called
    /// after it is released, so the owner replacing it is never held up.
    pub(crate) fn wake(&self) {
        let notify = match self.notify.try_lock() {
            Ok(slot) => slot.clone(),
            Err(_) => None,
        };
        if let Some(notify) = notify {
            notify.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_detached_and_silent() {
        let shared = AppCaptureShared::default();
        assert_eq!(
            shared.status(),
            AppCaptureStatus {
                attached: false,
                silent: true,
                reattachments: 0
            }
        );
        shared.set_attached(true);
        shared.set_silent(false);
        shared.count_reattachment();
        assert_eq!(
            shared.status(),
            AppCaptureStatus {
                attached: true,
                silent: false,
                reattachments: 1
            }
        );
    }
}
