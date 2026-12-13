//! Devices seen by the engine during `run`: the input file is the only
//! microphone; the translation goes either to a recording sink standing in
//! for the virtual cable, or to the real virtual cable.

use std::sync::Arc;

use anyvox_audio_win::{VbCableVirtualMic, WasapiDeviceCatalog};
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow, DeviceId, DeviceInfo, DeviceKind};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};

use crate::file_audio::{FileSink, FileSource, Recording};
use crate::replay_gate::ReplayGate;

/// Identifier of the microphone that plays the input file.
pub const FILE_INPUT: &str = "file-in";
/// Identifier of the recording sink standing in for the cable.
pub const FILE_OUTPUT: &str = "file-out";
/// Room of the recording sink, like a device buffer (200 ms at 48 kHz).
pub const FILE_SINK_CAPACITY: usize = 9_600;

/// Where the translation goes.
#[derive(Clone)]
enum Output {
    /// Recorded in memory.
    File(Recording),
    /// Played on real playback endpoints (the virtual cable).
    Devices(Arc<WasapiDeviceCatalog>),
}

impl std::fmt::Debug for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File(recording) => f.debug_tuple("File").field(recording).finish(),
            Self::Devices(_) => f.write_str("Devices"),
        }
    }
}

/// Catalog with the input file as its only microphone, replayed once
/// `gate` opens.
#[derive(Clone)]
pub struct RunCatalog {
    input: Arc<[f32]>,
    gate: ReplayGate,
    output: Output,
}

impl std::fmt::Debug for RunCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Lengths only: never the audio.
        f.debug_struct("RunCatalog")
            .field("input", &self.input.len())
            .field("gate", &self.gate)
            .field("output", &self.output)
            .finish()
    }
}

impl RunCatalog {
    /// Translation recorded into `recording`.
    pub fn to_file(input: Arc<[f32]>, gate: ReplayGate, recording: Recording) -> Self {
        Self {
            input,
            gate,
            output: Output::File(recording),
        }
    }

    /// Translation played on the system's playback endpoints.
    pub fn to_devices(
        input: Arc<[f32]>,
        gate: ReplayGate,
        devices: Arc<WasapiDeviceCatalog>,
    ) -> Self {
        Self {
            input,
            gate,
            output: Output::Devices(devices),
        }
    }

    fn file_device(id: &str, flow: DeviceFlow, kind: DeviceKind) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId::new(id),
            name: id.to_owned(),
            flow,
            kind,
            is_default: true,
        }
    }
}

impl DeviceCatalog for RunCatalog {
    fn list(&self, flow: DeviceFlow) -> Result<Vec<DeviceInfo>, ErrorCode> {
        match (flow, &self.output) {
            (DeviceFlow::Capture, _) => Ok(vec![Self::file_device(
                FILE_INPUT,
                flow,
                DeviceKind::Physical,
            )]),
            (DeviceFlow::Render, Output::File(_)) => Ok(vec![Self::file_device(
                FILE_OUTPUT,
                flow,
                DeviceKind::Virtual,
            )]),
            (DeviceFlow::Render, Output::Devices(devices)) => devices.list(flow),
        }
    }

    fn default_device(&self, flow: DeviceFlow) -> Result<Option<DeviceId>, ErrorCode> {
        match (flow, &self.output) {
            (DeviceFlow::Capture, _) => Ok(Some(DeviceId::new(FILE_INPUT))),
            (DeviceFlow::Render, Output::File(_)) => Ok(Some(DeviceId::new(FILE_OUTPUT))),
            (DeviceFlow::Render, Output::Devices(devices)) => devices.default_device(flow),
        }
    }

    fn open_capture(&self, id: &DeviceId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        if id.as_str() != FILE_INPUT {
            return Err(ErrorCode::DeviceNotFound);
        }
        Ok(Box::new(FileSource::new(
            Arc::clone(&self.input),
            self.gate.clone(),
        )))
    }

    fn open_render(&self, id: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode> {
        match &self.output {
            Output::File(recording) if id.as_str() == FILE_OUTPUT => Ok(Box::new(FileSink::new(
                recording.clone(),
                FILE_SINK_CAPACITY,
            ))),
            Output::File(_) => Err(ErrorCode::DeviceNotFound),
            Output::Devices(devices) => devices.open_render(id),
        }
    }

    fn set_change_notify(&self, notify: Notify) {
        if let Output::Devices(devices) = &self.output {
            devices.set_change_notify(notify);
        }
    }
}

/// Virtual microphone of `run`: the recording sink, or the real cable.
#[derive(Debug)]
pub enum RunVirtualMic {
    /// The recording sink, always present.
    File,
    /// The installed virtual cable.
    Cable(VbCableVirtualMic),
}

impl VirtualMic for RunVirtualMic {
    fn status(&self) -> Result<VirtualMicStatus, ErrorCode> {
        match self {
            Self::File => Ok(VirtualMicStatus::Ready {
                render_device: DeviceId::new(FILE_OUTPUT),
                is_default_microphone: false,
            }),
            Self::Cable(cable) => cable.status(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_mode_offers_the_file_and_the_recording_sink() {
        let catalog = RunCatalog::to_file(
            Arc::from(vec![0.0_f32; 4]),
            ReplayGate::new(),
            Recording::default(),
        );
        let capture = catalog.list(DeviceFlow::Capture).expect("listed");
        assert_eq!(capture[0].id.as_str(), FILE_INPUT);
        assert_eq!(capture[0].kind, DeviceKind::Physical);
        assert!(catalog.open_capture(&DeviceId::new(FILE_INPUT)).is_ok());
        assert!(catalog.open_render(&DeviceId::new(FILE_OUTPUT)).is_ok());
        assert_eq!(
            catalog.open_capture(&DeviceId::new("other")).err(),
            Some(ErrorCode::DeviceNotFound)
        );
        assert!(matches!(
            RunVirtualMic::File.status(),
            Ok(VirtualMicStatus::Ready { render_device, .. }) if render_device.as_str() == FILE_OUTPUT
        ));
    }

    #[test]
    fn debug_shows_no_samples() {
        let catalog = RunCatalog::to_file(
            Arc::from(vec![0.123_f32; 4]),
            ReplayGate::new(),
            Recording::default(),
        );
        let text = format!("{catalog:?}");
        assert!(!text.contains("0.123"), "{text}");
    }
}
