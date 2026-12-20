//! Watches audio endpoints and decides which ones the engine uses.
//!
//! The catalog's change callback only raises a flag; the engine thread then
//! re-reads the lists. Endpoints are chosen as follows:
//!
//! - microphone: the selected one if present, otherwise the system default
//!   (one made by another program included, never the virtual cable),
//!   otherwise none;
//! - outbound output: the playback end of the virtual microphone in the
//!   call mode; the headphones in the "try my voice" mode (the selected
//!   ones if present, otherwise the default playback endpoint, one made by
//!   another program included, never the virtual cable); in the "speak" mode the chosen output,
//!   which may be the virtual cable, otherwise as for the headphones;
//! - inbound source: the chosen call application (listed with
//!   [`scan_apps`]); inbound output: the headphones, chosen as above.
//!
//! The endpoints chosen are published with their names ([`used_device`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::api::snapshot::{DevicesSnapshot, UsedDevice};
use crate::error::ErrorCode;
use crate::ports::app_audio::AppAudioCatalog;
use crate::ports::clock::Timestamp;
use crate::ports::devices::{DeviceCatalog, DeviceFlow, DeviceId, DeviceInfo, DeviceKind};
use crate::ports::notify::Notify;
use crate::ports::virtual_mic::{VirtualMic, VirtualMicStatus};

/// Time between two attempts to reopen a missing stream when nothing changed.
pub const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// Change flag raised by the catalog, and the time of the last scan.
#[derive(Debug)]
pub struct DeviceWatch {
    changed: Arc<AtomicBool>,
    last_scan: Option<Timestamp>,
}

impl DeviceWatch {
    /// Registers on `catalog`; the first [`DeviceWatch::due`] is true.
    pub fn new(catalog: &dyn DeviceCatalog) -> Self {
        let changed = Arc::new(AtomicBool::new(true));
        let flag = Arc::clone(&changed);
        catalog.set_change_notify(Notify::new(move || flag.store(true, Ordering::Release)));
        Self {
            changed,
            last_scan: None,
        }
    }

    /// Like [`DeviceWatch::new`], also registered on the application list.
    pub fn with_apps(catalog: &dyn DeviceCatalog, apps: &dyn AppAudioCatalog) -> Self {
        let watch = Self::new(catalog);
        let flag = Arc::clone(&watch.changed);
        apps.set_change_notify(Notify::new(move || flag.store(true, Ordering::Release)));
        watch
    }

    /// Whether the lists should be read again: something changed, or a
    /// stream is missing (`retry`) and the last scan is old enough.
    pub fn due(&mut self, now: Timestamp, retry: bool) -> bool {
        let changed = self.changed.swap(false, Ordering::AcqRel);
        let stale = self
            .last_scan
            .is_none_or(|at| now.saturating_duration_since(at) >= RETRY_INTERVAL);
        if changed || (retry && stale) {
            self.last_scan = Some(now);
            return true;
        }
        false
    }

    /// Asks for a scan at the next [`DeviceWatch::due`].
    pub fn request(&self) {
        self.changed.store(true, Ordering::Release);
    }
}

/// Reads the endpoint lists and the virtual microphone status into
/// `devices`, keeping the previous value of anything that failed; returns
/// the first error.
pub fn scan(
    catalog: &dyn DeviceCatalog,
    virtual_mic: &dyn VirtualMic,
    devices: &mut DevicesSnapshot,
) -> Option<ErrorCode> {
    let mut error = None;
    match catalog.list(DeviceFlow::Capture) {
        Ok(list) => devices.capture = list,
        Err(code) => error = error.or(Some(code)),
    }
    match catalog.list(DeviceFlow::Render) {
        Ok(list) => devices.render = list,
        Err(code) => error = error.or(Some(code)),
    }
    match virtual_mic.status() {
        Ok(status) => devices.virtual_mic = status,
        Err(code) => error = error.or(Some(code)),
    }
    error
}

/// Reads whether per-application capture works and, if so, the
/// applications producing audio into `devices`, keeping the previous list
/// if it failed; returns the error.
pub fn scan_apps(apps: &dyn AppAudioCatalog, devices: &mut DevicesSnapshot) -> Option<ErrorCode> {
    devices.app_capture_supported = apps.is_supported();
    if !devices.app_capture_supported {
        devices.apps.clear();
        return None;
    }
    match apps.list() {
        Ok(list) => {
            devices.apps = list;
            None
        }
        Err(code) => Some(code),
    }
}

/// Microphone to capture: the selected one if listed, otherwise the default
/// recording endpoint, hardware or made by another program (noise removal, a
/// headset's software); never the virtual cable.
pub fn resolve_microphone(capture: &[DeviceInfo], selected: Option<&DeviceId>) -> Option<DeviceId> {
    if let Some(id) = selected
        && capture.iter().any(|d| &d.id == id)
    {
        return Some(id.clone());
    }
    capture
        .iter()
        .find(|d| d.is_default && d.kind != DeviceKind::Virtual)
        .map(|d| d.id.clone())
}

/// Playback endpoint carrying outbound audio to the call.
pub fn resolve_cable(status: &VirtualMicStatus) -> Option<DeviceId> {
    match status {
        VirtualMicStatus::Ready { render_device, .. } => Some(render_device.clone()),
        VirtualMicStatus::Missing => None,
    }
}

/// Headphones to play to: the selected endpoint if listed, otherwise the
/// default playback endpoint, hardware or made by another program (surround
/// sound of a headset, mixer); never the virtual cable.
pub fn resolve_headphones(
    render: &[DeviceInfo],
    selected: Option<&DeviceId>,
    cable: Option<&DeviceId>,
) -> Option<DeviceId> {
    if let Some(id) = selected
        && Some(id) != cable
        && render.iter().any(|d| &d.id == id)
    {
        return Some(id.clone());
    }
    render
        .iter()
        .find(|d| d.is_default && d.kind != DeviceKind::Virtual && Some(&d.id) != cable)
        .map(|d| d.id.clone())
}

/// Endpoint the "speak" mode plays to: the virtual cable when it is the
/// selected one and listed, otherwise as [`resolve_headphones`].
pub fn resolve_speak_output(
    render: &[DeviceInfo],
    selected: Option<&DeviceId>,
    cable: Option<&DeviceId>,
) -> Option<DeviceId> {
    if let Some(id) = selected
        && Some(id) == cable
        && render.iter().any(|d| &d.id == id)
    {
        return Some(id.clone());
    }
    resolve_headphones(render, selected, cable)
}

/// The endpoint `id` among `list`, with its name; `None` when it is not
/// listed (or there is none).
pub fn used_device(list: &[DeviceInfo], id: Option<&DeviceId>) -> Option<UsedDevice> {
    let id = id?;
    list.iter().find(|d| &d.id == id).map(|d| UsedDevice {
        id: d.id.clone(),
        name: d.name.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_device_carries_the_listed_name() {
        let list = [info("usb", DeviceKind::Physical, true)];
        let usb = DeviceId::new("usb");
        assert_eq!(
            used_device(&list, Some(&usb)),
            Some(UsedDevice {
                id: usb,
                name: "usb".to_owned()
            })
        );
        assert_eq!(used_device(&list, Some(&DeviceId::new("gone"))), None);
        assert_eq!(used_device(&list, None), None);
    }

    fn info(id: &str, kind: DeviceKind, is_default: bool) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId::new(id),
            name: id.to_owned(),
            flow: DeviceFlow::Capture,
            kind,
            is_default,
        }
    }

    #[test]
    fn selected_microphone_first_then_default_never_the_cable() {
        let list = [
            info("cable", DeviceKind::Virtual, true),
            info("headset", DeviceKind::Physical, false),
        ];
        let headset = DeviceId::new("headset");
        assert_eq!(resolve_microphone(&list, Some(&headset)), Some(headset));
        assert_eq!(resolve_microphone(&list, None), None, "cable never a mic");
        let list = [info("usb", DeviceKind::Physical, true)];
        assert_eq!(
            resolve_microphone(&list, Some(&DeviceId::new("gone"))),
            Some(DeviceId::new("usb"))
        );
    }

    #[test]
    fn headphones_are_selected_or_physical_default_never_the_cable() {
        let list = [
            info("cable-in", DeviceKind::Virtual, true),
            info("speakers", DeviceKind::Physical, false),
        ];
        let cable = DeviceId::new("cable-in");
        let speakers = DeviceId::new("speakers");
        assert_eq!(
            resolve_headphones(&list, Some(&speakers), Some(&cable)),
            Some(speakers)
        );
        assert_eq!(resolve_headphones(&list, Some(&cable), Some(&cable)), None);
        assert_eq!(resolve_headphones(&list, None, Some(&cable)), None);
        let list = [info("usb", DeviceKind::Physical, true)];
        assert_eq!(
            resolve_headphones(&list, Some(&DeviceId::new("gone")), None),
            Some(DeviceId::new("usb"))
        );
    }

    #[test]
    fn a_default_made_by_another_program_is_used() {
        let list = [
            info("surround", DeviceKind::Software, true),
            info("headset", DeviceKind::Physical, false),
        ];
        let surround = Some(DeviceId::new("surround"));
        assert_eq!(resolve_headphones(&list, None, None), surround);
        assert_eq!(resolve_speak_output(&list, None, None), surround);
        assert_eq!(resolve_microphone(&list, None), surround);
        // The cable's other endpoint, which is not the one spoken to.
        let list = [info("cable-16ch", DeviceKind::Virtual, true)];
        let cable = DeviceId::new("cable-in");
        assert_eq!(resolve_headphones(&list, None, Some(&cable)), None);
    }

    #[test]
    fn speaking_goes_to_the_cable_only_when_selected() {
        let list = [
            info("cable-in", DeviceKind::Virtual, true),
            info("speakers", DeviceKind::Physical, false),
        ];
        let cable = DeviceId::new("cable-in");
        let speakers = DeviceId::new("speakers");
        let speak = |selected, cable| resolve_speak_output(&list, selected, cable);
        assert_eq!(speak(Some(&cable), Some(&cable)), Some(cable.clone()));
        assert_eq!(speak(Some(&speakers), Some(&cable)), Some(speakers.clone()));
        assert_eq!(speak(None, Some(&cable)), None);
        assert_eq!(speak(None, None), None);
        let gone = DeviceId::new("gone");
        assert_eq!(speak(Some(&gone), Some(&gone)), None, "not listed");
    }

    #[test]
    fn cable_comes_from_the_virtual_microphone() {
        assert_eq!(resolve_cable(&VirtualMicStatus::Missing), None);
        let ready = VirtualMicStatus::Ready {
            render_device: DeviceId::new("cable-in"),
            is_default_microphone: false,
        };
        assert_eq!(resolve_cable(&ready), Some(DeviceId::new("cable-in")));
    }
}
