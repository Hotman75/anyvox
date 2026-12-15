//! Fake audio endpoints: devices, per-application capture and virtual
//! microphone, all driven by the test.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppAudioInfo, AppId};
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow, DeviceId, DeviceInfo, DeviceKind};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::StreamState;
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};

use crate::fake_sink::{FakeSink, FakeSinkHandle, Recording};
use crate::fake_source::{FakeSource, FakeSourceHandle};
use crate::shared::Shared;

/// Queue size, in samples, of the sinks opened by [`FakeDevices`] (200 ms at 48 kHz).
pub const FAKE_SINK_CAPACITY: usize = 9_600;

#[derive(Debug)]
struct State {
    devices: Vec<DeviceInfo>,
    apps: Vec<AppAudioInfo>,
    app_capture_supported: bool,
    virtual_mic: VirtualMicStatus,
    captures: Vec<(DeviceId, FakeSourceHandle)>,
    renders: Vec<(DeviceId, FakeSinkHandle)>,
    app_captures: Vec<(AppId, FakeSourceHandle)>,
    sink_recording: Recording,
    notify: Option<Notify>,
}

/// Implements [`DeviceCatalog`], [`AppAudioCatalog`] and [`VirtualMic`] over
/// a device list edited by the test through a [`FakeDevicesHandle`].
#[derive(Debug)]
pub struct FakeDevices {
    shared: Shared<State>,
}

/// Test-side control of a [`FakeDevices`].
#[derive(Clone, Debug)]
pub struct FakeDevicesHandle {
    shared: Shared<State>,
}

/// Builds a [`DeviceInfo`] whose name is its identifier.
pub fn device(id: &str, flow: DeviceFlow, kind: DeviceKind, is_default: bool) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId::new(id),
        name: id.to_owned(),
        flow,
        kind,
        is_default,
    }
}

impl FakeDevices {
    /// No device, no application, no virtual microphone; per-application
    /// capture supported.
    pub fn new() -> (Self, FakeDevicesHandle) {
        let shared = Shared::new(State {
            devices: Vec::new(),
            apps: Vec::new(),
            app_capture_supported: true,
            virtual_mic: VirtualMicStatus::Missing,
            captures: Vec::new(),
            renders: Vec::new(),
            app_captures: Vec::new(),
            sink_recording: Recording::All,
            notify: None,
        });
        (
            Self {
                shared: shared.clone(),
            },
            FakeDevicesHandle { shared },
        )
    }
}

impl State {
    fn find(&self, id: &DeviceId, flow: DeviceFlow) -> Result<(), ErrorCode> {
        match self.devices.iter().find(|d| &d.id == id) {
            Some(d) if d.flow == flow => Ok(()),
            Some(_) => Err(ErrorCode::DeviceUnavailable),
            None => Err(ErrorCode::DeviceNotFound),
        }
    }
}

impl DeviceCatalog for FakeDevices {
    fn list(&self, flow: DeviceFlow) -> Result<Vec<DeviceInfo>, ErrorCode> {
        let state = self.shared.lock();
        Ok(state
            .devices
            .iter()
            .filter(|d| d.flow == flow)
            .cloned()
            .collect())
    }

    fn default_device(&self, flow: DeviceFlow) -> Result<Option<DeviceId>, ErrorCode> {
        let state = self.shared.lock();
        Ok(state
            .devices
            .iter()
            .find(|d| d.flow == flow && d.is_default)
            .map(|d| d.id.clone()))
    }

    fn open_capture(&self, id: &DeviceId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        let mut state = self.shared.lock();
        state.find(id, DeviceFlow::Capture)?;
        let (source, handle) = FakeSource::new();
        state.captures.push((id.clone(), handle));
        Ok(Box::new(source))
    }

    fn open_render(&self, id: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode> {
        let mut state = self.shared.lock();
        state.find(id, DeviceFlow::Render)?;
        let (sink, handle) = FakeSink::with_recording(FAKE_SINK_CAPACITY, state.sink_recording);
        state.renders.push((id.clone(), handle));
        Ok(Box::new(sink))
    }

    fn set_change_notify(&self, notify: Notify) {
        self.shared.lock().notify = Some(notify);
    }
}

impl AppAudioCatalog for FakeDevices {
    fn is_supported(&self) -> bool {
        self.shared.lock().app_capture_supported
    }

    fn list(&self) -> Result<Vec<AppAudioInfo>, ErrorCode> {
        let state = self.shared.lock();
        if !state.app_capture_supported {
            return Err(ErrorCode::AppCaptureUnsupported);
        }
        Ok(state.apps.clone())
    }

    fn open_capture(&self, app: &AppId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        let mut state = self.shared.lock();
        if !state.app_capture_supported {
            return Err(ErrorCode::AppCaptureUnsupported);
        }
        if !state.apps.iter().any(|a| &a.id == app) {
            return Err(ErrorCode::AppNotFound);
        }
        let (source, handle) = FakeSource::new();
        state.app_captures.push((app.clone(), handle));
        Ok(Box::new(source))
    }
}

impl VirtualMic for FakeDevices {
    fn status(&self) -> Result<VirtualMicStatus, ErrorCode> {
        Ok(self.shared.lock().virtual_mic.clone())
    }
}

impl FakeDevicesHandle {
    /// Adds an endpoint and signals a change.
    pub fn add_device(&self, info: DeviceInfo) {
        self.change(|state| state.devices.push(info));
    }

    /// Removes an endpoint, fails its open streams with
    /// [`ErrorCode::DeviceLost`] and signals a change.
    pub fn remove_device(&self, id: &DeviceId) {
        self.change(|state| {
            state.devices.retain(|d| &d.id != id);
            let lost = StreamState::Failed(ErrorCode::DeviceLost);
            for (_, handle) in state.captures.iter().filter(|(d, _)| d == id) {
                handle.set_state(lost);
            }
            for (_, handle) in state.renders.iter().filter(|(d, _)| d == id) {
                handle.set_state(lost);
            }
        });
    }

    /// Makes `id` the only default endpoint of its flow and signals a change.
    pub fn set_default(&self, id: &DeviceId) {
        self.change(|state| {
            let Some(flow) = state.devices.iter().find(|d| &d.id == id).map(|d| d.flow) else {
                return;
            };
            for d in state.devices.iter_mut().filter(|d| d.flow == flow) {
                d.is_default = &d.id == id;
            }
        });
    }

    /// Replaces the list of applications producing audio, fails the open
    /// captures of applications no longer listed with
    /// [`ErrorCode::AppNotFound`] and signals a change.
    pub fn set_apps(&self, apps: Vec<AppAudioInfo>) {
        self.change(|state| {
            state.apps = apps;
            let gone = StreamState::Failed(ErrorCode::AppNotFound);
            for (app, handle) in &state.app_captures {
                if !state.apps.iter().any(|a| &a.id == app) {
                    handle.set_state(gone);
                }
            }
        });
    }

    /// Replaces the list of applications like [`Self::set_apps`], but the
    /// open captures of applications no longer listed wait for them, as the
    /// system's do: [`StreamState::Recovering`], then running once back.
    pub fn set_apps_keeping_captures(&self, apps: Vec<AppAudioInfo>) {
        self.change(|state| {
            state.apps = apps;
            for (app, handle) in &state.app_captures {
                let listed = state.apps.iter().any(|a| &a.id == app);
                handle.set_state(if listed {
                    StreamState::Running
                } else {
                    StreamState::Recovering
                });
            }
        });
    }

    /// Sets whether per-application capture is supported and signals a change.
    pub fn set_app_capture_supported(&self, supported: bool) {
        self.change(|state| state.app_capture_supported = supported);
    }

    /// What the sinks opened from now on keep of their audio
    /// ([`Recording::CountersOnly`] for long runs).
    pub fn set_sink_recording(&self, recording: Recording) {
        self.shared.lock().sink_recording = recording;
    }

    /// Sets the virtual microphone status and signals a change.
    pub fn set_virtual_mic(&self, status: VirtualMicStatus) {
        self.change(|state| state.virtual_mic = status);
    }

    /// Latest capture stream opened on `id`.
    pub fn capture(&self, id: &DeviceId) -> Option<FakeSourceHandle> {
        latest(&self.shared.lock().captures, id)
    }

    /// Latest playback stream opened on `id`.
    pub fn render(&self, id: &DeviceId) -> Option<FakeSinkHandle> {
        latest(&self.shared.lock().renders, id)
    }

    /// Latest capture opened on application `app`.
    pub fn app_capture(&self, app: &AppId) -> Option<FakeSourceHandle> {
        latest(&self.shared.lock().app_captures, app)
    }

    fn change(&self, edit: impl FnOnce(&mut State)) {
        let notify = {
            let mut state = self.shared.lock();
            edit(&mut state);
            state.notify.clone()
        };
        if let Some(notify) = notify {
            notify.notify();
        }
    }
}

fn latest<K: PartialEq, H: Clone>(opened: &[(K, H)], key: &K) -> Option<H> {
    opened
        .iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, h)| h.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn mic() -> DeviceInfo {
        device("mic", DeviceFlow::Capture, DeviceKind::Physical, true)
    }

    #[test]
    fn lists_by_flow_and_finds_default() {
        let (devices, handle) = FakeDevices::new();
        handle.add_device(mic());
        handle.add_device(device(
            "cable",
            DeviceFlow::Render,
            DeviceKind::Virtual,
            false,
        ));
        assert_eq!(
            DeviceCatalog::list(&devices, DeviceFlow::Capture).unwrap(),
            vec![mic()]
        );
        assert_eq!(
            devices.default_device(DeviceFlow::Capture).unwrap(),
            Some(DeviceId::new("mic"))
        );
        assert_eq!(devices.default_device(DeviceFlow::Render).unwrap(), None);

        handle.set_default(&DeviceId::new("cable"));
        assert_eq!(
            devices.default_device(DeviceFlow::Render).unwrap(),
            Some(DeviceId::new("cable"))
        );
    }

    #[test]
    fn opened_capture_is_reachable_and_fails_when_removed() {
        let (devices, handle) = FakeDevices::new();
        handle.add_device(mic());
        let id = DeviceId::new("mic");
        let mut source = DeviceCatalog::open_capture(&devices, &id).unwrap();
        handle.capture(&id).unwrap().push(&[0.25]);
        let mut out = [0.0];
        assert_eq!(source.read(&mut out), 1);

        handle.remove_device(&id);
        assert_eq!(
            source.health().state,
            StreamState::Failed(ErrorCode::DeviceLost)
        );
        assert_eq!(
            DeviceCatalog::open_capture(&devices, &id).err(),
            Some(ErrorCode::DeviceNotFound)
        );
    }

    #[test]
    fn wrong_flow_is_unavailable() {
        let (devices, handle) = FakeDevices::new();
        handle.add_device(mic());
        assert_eq!(
            devices.open_render(&DeviceId::new("mic")).err(),
            Some(ErrorCode::DeviceUnavailable)
        );
    }

    #[test]
    fn changes_are_notified() {
        let (devices, handle) = FakeDevices::new();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        DeviceCatalog::set_change_notify(
            &devices,
            Notify::new(move || {
                seen.fetch_add(1, Ordering::Relaxed);
            }),
        );
        handle.add_device(mic());
        handle.remove_device(&DeviceId::new("mic"));
        handle.set_app_capture_supported(false);
        assert_eq!(count.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn app_capture_follows_support_and_list() {
        let (devices, handle) = FakeDevices::new();
        let app = AppId::new("app-1");
        assert_eq!(
            AppAudioCatalog::open_capture(&devices, &app).err(),
            Some(ErrorCode::AppNotFound)
        );
        handle.set_apps(vec![AppAudioInfo {
            id: app.clone(),
            display_name: "App".to_owned(),
            is_browser: false,
        }]);
        let source = AppAudioCatalog::open_capture(&devices, &app).unwrap();
        assert!(handle.app_capture(&app).is_some());

        handle.set_apps(Vec::new());
        assert_eq!(
            source.health().state,
            StreamState::Failed(ErrorCode::AppNotFound)
        );

        handle.set_app_capture_supported(false);
        assert!(!devices.is_supported());
        assert_eq!(
            AppAudioCatalog::list(&devices).err(),
            Some(ErrorCode::AppCaptureUnsupported)
        );
    }

    #[test]
    fn virtual_mic_status_is_settable() {
        let (devices, handle) = FakeDevices::new();
        assert_eq!(devices.status().unwrap(), VirtualMicStatus::Missing);
        let ready = VirtualMicStatus::Ready {
            render_device: DeviceId::new("cable"),
            is_default_microphone: false,
        };
        handle.set_virtual_mic(ready.clone());
        assert_eq!(devices.status().unwrap(), ready);
    }
}
