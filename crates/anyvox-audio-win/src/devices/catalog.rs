//! [`DeviceCatalog`] over WASAPI.

use std::fmt;
use std::sync::{Arc, Mutex};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow, DeviceId, DeviceInfo};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;
use wasapi::Role;

use super::endpoints::{active, default_id, enumerator};
use super::notifications::{ChangeWatcher, NotifySlot};
use crate::capture::EndpointCapture;
use crate::com::on_mta_thread;
use crate::render::EndpointRender;

/// Lists, watches and opens the system's audio endpoints.
///
/// Identifiers are the endpoint ids of Windows, stable across restarts.
/// The virtual cable and the endpoints of other programs are listed too,
/// marked by their `anyvox_core::ports::devices::DeviceKind`; keeping them out of the
/// microphone choice is up to the caller. "Default" means the default for
/// the console role.
pub struct WasapiDeviceCatalog {
    notify: NotifySlot,
    _watcher: ChangeWatcher,
}

impl WasapiDeviceCatalog {
    /// Connects to the audio service and starts watching endpoint changes.
    pub fn new() -> Result<Self, ErrorCode> {
        let notify: NotifySlot = Arc::new(Mutex::new(Notify::noop()));
        let watcher = ChangeWatcher::start(Arc::clone(&notify))?;
        Ok(Self {
            notify,
            _watcher: watcher,
        })
    }
}

impl DeviceCatalog for WasapiDeviceCatalog {
    fn list(&self, flow: DeviceFlow) -> Result<Vec<DeviceInfo>, ErrorCode> {
        on_mta_thread(|| {
            let endpoints = active(&enumerator()?, flow)?;
            Ok(endpoints
                .into_iter()
                .map(|endpoint| endpoint.info)
                .collect())
        })
    }

    fn default_device(&self, flow: DeviceFlow) -> Result<Option<DeviceId>, ErrorCode> {
        on_mta_thread(|| default_id(&enumerator()?, flow, Role::Console))
    }

    fn open_capture(&self, id: &DeviceId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        Ok(Box::new(EndpointCapture::open(id)?))
    }

    fn open_render(&self, id: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode> {
        Ok(Box::new(EndpointRender::open(id)?))
    }

    fn set_change_notify(&self, notify: Notify) {
        if let Ok(mut slot) = self.notify.lock() {
            *slot = notify;
        }
    }
}

impl fmt::Debug for WasapiDeviceCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WasapiDeviceCatalog")
            .finish_non_exhaustive()
    }
}
