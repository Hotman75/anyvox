//! Devices and application seen by the engine during `two-way` (and
//! `listen`): one file plays as the microphone, another as the call
//! application; what the user hears (the headphones) is recorded in memory,
//! and what goes to the call (the virtual cable) too, or else is played
//! into the installed virtual cable. With the recordings only, no device is
//! involved.

use std::sync::Arc;

use anyvox_audio_win::WasapiDeviceCatalog;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppAudioInfo, AppId};
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow, DeviceId, DeviceInfo, DeviceKind};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;

use crate::catalog::{FILE_INPUT, FILE_OUTPUT, FILE_SINK_CAPACITY};
use crate::file_audio::{FileSink, FileSource, Recording};
use crate::replay_gate::ReplayGate;

/// Identifier of the recording sink standing in for the headphones.
pub const FILE_HEADPHONES: &str = "file-headphones";
/// Identifier of the application that plays the call file.
pub const FILE_CALL: &str = "file-call";

/// Where what goes to the call is played.
#[derive(Clone)]
enum Sent {
    /// Recorded in memory.
    File(Recording),
    /// Played on the system's playback endpoints (the virtual cable).
    Devices(Arc<WasapiDeviceCatalog>),
}

/// The microphone file, the call file (both replayed once `gate` opens),
/// what goes to the call and the headphones' recording.
#[derive(Clone)]
pub struct TwoWayCatalog {
    mic: Arc<[f32]>,
    call: Arc<[f32]>,
    gate: ReplayGate,
    sent: Sent,
    heard: Recording,
}

impl std::fmt::Debug for TwoWayCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Lengths only: never the audio.
        f.debug_struct("TwoWayCatalog")
            .field("mic", &self.mic.len())
            .field("call", &self.call.len())
            .field("gate", &self.gate)
            .finish_non_exhaustive()
    }
}

impl TwoWayCatalog {
    /// `mic` and `call` (mono, 48 kHz) start together when `gate` opens;
    /// what goes to the call lands in `sent`, what the user hears in
    /// `heard`.
    pub fn new(
        mic: Arc<[f32]>,
        call: Arc<[f32]>,
        gate: ReplayGate,
        sent: Recording,
        heard: Recording,
    ) -> Self {
        Self {
            mic,
            call,
            gate,
            sent: Sent::File(sent),
            heard,
        }
    }

    /// As [`TwoWayCatalog::new`], but what goes to the call is played on the
    /// system's playback endpoints (the engine picks the virtual cable),
    /// listed next to the headphones' recording (the default physical
    /// endpoint).
    pub fn to_devices(
        mic: Arc<[f32]>,
        call: Arc<[f32]>,
        gate: ReplayGate,
        system: Arc<WasapiDeviceCatalog>,
        heard: Recording,
    ) -> Self {
        Self {
            mic,
            call,
            gate,
            sent: Sent::Devices(system),
            heard,
        }
    }

    fn device(id: &str, flow: DeviceFlow, kind: DeviceKind) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId::new(id),
            name: id.to_owned(),
            flow,
            kind,
            is_default: true,
        }
    }
}

impl DeviceCatalog for TwoWayCatalog {
    fn list(&self, flow: DeviceFlow) -> Result<Vec<DeviceInfo>, ErrorCode> {
        Ok(match (flow, &self.sent) {
            (DeviceFlow::Capture, _) => {
                vec![Self::device(FILE_INPUT, flow, DeviceKind::Physical)]
            }
            (DeviceFlow::Render, Sent::File(_)) => vec![
                Self::device(FILE_OUTPUT, flow, DeviceKind::Virtual),
                Self::device(FILE_HEADPHONES, flow, DeviceKind::Physical),
            ],
            (DeviceFlow::Render, Sent::Devices(system)) => {
                // The system's endpoints are never the default here: the
                // headphones stay the recording.
                let mut render: Vec<DeviceInfo> = system
                    .list(flow)?
                    .into_iter()
                    .map(|device| DeviceInfo {
                        is_default: false,
                        ..device
                    })
                    .collect();
                render.push(Self::device(FILE_HEADPHONES, flow, DeviceKind::Physical));
                render
            }
        })
    }

    fn default_device(&self, flow: DeviceFlow) -> Result<Option<DeviceId>, ErrorCode> {
        Ok(Some(DeviceId::new(match flow {
            DeviceFlow::Capture => FILE_INPUT,
            DeviceFlow::Render => FILE_HEADPHONES,
        })))
    }

    fn open_capture(&self, id: &DeviceId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        if id.as_str() != FILE_INPUT {
            return Err(ErrorCode::DeviceNotFound);
        }
        Ok(Box::new(FileSource::new(
            Arc::clone(&self.mic),
            self.gate.clone(),
        )))
    }

    fn open_render(&self, id: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode> {
        let recording = match (id.as_str(), &self.sent) {
            (FILE_HEADPHONES, _) => &self.heard,
            (FILE_OUTPUT, Sent::File(sent)) => sent,
            (_, Sent::Devices(system)) => return system.open_render(id),
            _ => return Err(ErrorCode::DeviceNotFound),
        };
        Ok(Box::new(FileSink::new(
            recording.clone(),
            FILE_SINK_CAPACITY,
        )))
    }

    fn set_change_notify(&self, notify: Notify) {
        // The recordings never change; the system's endpoints may.
        if let Sent::Devices(system) = &self.sent {
            system.set_change_notify(notify);
        }
    }
}

impl AppAudioCatalog for TwoWayCatalog {
    fn is_supported(&self) -> bool {
        true
    }

    fn list(&self) -> Result<Vec<AppAudioInfo>, ErrorCode> {
        Ok(vec![AppAudioInfo {
            id: AppId::new(FILE_CALL),
            display_name: FILE_CALL.to_owned(),
            is_browser: false,
        }])
    }

    fn open_capture(&self, app: &AppId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        if app.as_str() != FILE_CALL {
            return Err(ErrorCode::AppNotFound);
        }
        Ok(Box::new(FileSource::new(
            Arc::clone(&self.call),
            self.gate.clone(),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> TwoWayCatalog {
        TwoWayCatalog::new(
            Arc::from(vec![0.123_f32; 4]),
            Arc::from(vec![0.456_f32; 4]),
            ReplayGate::new(),
            Recording::default(),
            Recording::default(),
        )
    }

    #[test]
    fn offers_the_files_the_cable_and_the_headphones() {
        let catalog = catalog();
        let render = DeviceCatalog::list(&catalog, DeviceFlow::Render).expect("listed");
        assert_eq!(render.len(), 2);
        assert_eq!(render[0].kind, DeviceKind::Virtual);
        assert_eq!(render[1].id.as_str(), FILE_HEADPHONES);
        assert_eq!(render[1].kind, DeviceKind::Physical);
        assert!(DeviceCatalog::open_capture(&catalog, &DeviceId::new(FILE_INPUT)).is_ok());
        assert!(catalog.open_render(&DeviceId::new(FILE_OUTPUT)).is_ok());
        assert!(catalog.open_render(&DeviceId::new(FILE_HEADPHONES)).is_ok());
        assert!(catalog.open_render(&DeviceId::new("other")).is_err());
    }

    #[test]
    fn plays_the_call_file_as_the_call_application() {
        let catalog = catalog();
        assert!(AppAudioCatalog::is_supported(&catalog));
        let apps = AppAudioCatalog::list(&catalog).expect("listed");
        assert_eq!(apps[0].id.as_str(), FILE_CALL);
        assert!(AppAudioCatalog::open_capture(&catalog, &AppId::new(FILE_CALL)).is_ok());
        assert_eq!(
            AppAudioCatalog::open_capture(&catalog, &AppId::new("other")).err(),
            Some(ErrorCode::AppNotFound)
        );
    }

    #[test]
    fn debug_shows_no_samples() {
        let text = format!("{:?}", catalog());
        assert!(!text.contains("0.123") && !text.contains("0.456"), "{text}");
    }
}
