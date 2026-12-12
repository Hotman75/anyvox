//! Endpoint change notifications, delivered from a dedicated MTA thread that
//! holds the system registration.

use std::fmt;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::notify::Notify;
use wasapi::DeviceEventCallbacks;

use super::endpoints::enumerator;
use crate::com::join_mta;
use crate::error::device_error;

/// Callback shared between the owner, who replaces it, and the system
/// thread that calls it.
pub(crate) type NotifySlot = Arc<Mutex<Notify>>;

/// Calls the slot's callback when an endpoint is added, removed, enabled or
/// disabled, or when a default endpoint changes. Unregisters when dropped.
pub(crate) struct ChangeWatcher {
    shutdown: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl ChangeWatcher {
    /// Registers for notifications; fails if the audio service is unusable.
    pub(crate) fn start(slot: NotifySlot) -> Result<Self, ErrorCode> {
        let (shutdown, wait) = mpsc::channel::<()>();
        let (reply, registered) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("anyvox-device-watch".into())
            .spawn(move || {
                // First in, last out: the registration is released before
                // the thread leaves the MTA.
                let com = join_mta();
                let registration = com.as_ref().map_err(|code| *code).and_then(|_| {
                    enumerator()?
                        .register_notification_callback(callbacks(&slot))
                        .map_err(|err| device_error(&err))
                });
                let failed = registration.as_ref().err().copied();
                let _ = reply.send(failed);
                if failed.is_none() {
                    // Blocks until the owner drops its sender.
                    let _ = wait.recv();
                }
                drop(registration);
                drop(com);
            })
            .map_err(|_| ErrorCode::Internal)?;
        let mut watcher = Self {
            shutdown: Some(shutdown),
            thread: Some(thread),
        };
        match registered.recv() {
            Ok(None) => Ok(watcher),
            Ok(Some(code)) => {
                watcher.stop();
                Err(code)
            }
            Err(_) => {
                watcher.stop();
                Err(ErrorCode::Internal)
            }
        }
    }

    fn stop(&mut self) {
        self.shutdown.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for ChangeWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

impl fmt::Debug for ChangeWatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChangeWatcher").finish_non_exhaustive()
    }
}

fn callbacks(slot: &NotifySlot) -> DeviceEventCallbacks {
    let mut callbacks = DeviceEventCallbacks::new();
    let fire = |slot: &NotifySlot| {
        let slot = Arc::clone(slot);
        move || {
            // Cloned under the lock, called after it is released: the
            // callback never runs while the owner is blocked replacing it.
            let notify = slot.lock().ok().map(|notify| notify.clone());
            if let Some(notify) = notify {
                notify.notify();
            }
        }
    };
    let on_state = fire(slot);
    callbacks.set_device_state_callback(move |_, _| on_state());
    let on_added = fire(slot);
    callbacks.set_device_added_callback(move |_| on_added());
    let on_removed = fire(slot);
    callbacks.set_device_removed_callback(move |_| on_removed());
    let on_default = fire(slot);
    callbacks.set_default_device_callback(move |_, _, _| on_default());
    callbacks
}
