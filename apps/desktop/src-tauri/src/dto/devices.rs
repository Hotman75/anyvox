//! Devices, applications and virtual microphone status.

use anyvox_core::api::snapshot::{DevicesInUse, DevicesSnapshot, UsedDevice};
use anyvox_core::ports::app_audio::AppAudioInfo;
use anyvox_core::ports::devices::{DeviceFlow, DeviceInfo, DeviceKind};
use anyvox_core::ports::virtual_mic::VirtualMicStatus;
use serde::Serialize;

/// One audio endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDto {
    /// Stable identifier.
    pub id: String,
    /// Name shown to the user (given by Windows).
    pub name: String,
    /// `capture` or `render`.
    pub flow: &'static str,
    /// `physical` or `virtual`.
    pub kind: &'static str,
    /// Whether it is the system default for its flow.
    pub is_default: bool,
}

impl From<DeviceInfo> for DeviceDto {
    fn from(info: DeviceInfo) -> Self {
        Self {
            id: info.id.as_str().to_owned(),
            name: info.name,
            flow: match info.flow {
                DeviceFlow::Capture => "capture",
                DeviceFlow::Render => "render",
            },
            kind: match info.kind {
                DeviceKind::Physical => "physical",
                DeviceKind::Virtual => "virtual",
                DeviceKind::Software => "software",
            },
            is_default: info.is_default,
        }
    }
}

/// One application producing audio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppDto {
    /// Stable identifier.
    pub id: String,
    /// Name shown to the user.
    pub display_name: String,
    /// Whether it is a web browser (its whole volume is lowered in
    /// "listen" mode, every tab included).
    pub is_browser: bool,
}

impl From<AppAudioInfo> for AppDto {
    fn from(info: AppAudioInfo) -> Self {
        Self {
            id: info.id.as_str().to_owned(),
            display_name: info.display_name,
            is_browser: info.is_browser,
        }
    }
}

/// Virtual microphone status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum VirtualMicDto {
    /// No virtual cable installed.
    Missing,
    /// Installed and usable.
    #[serde(rename_all = "camelCase")]
    Ready {
        /// Playback end the engine writes to.
        render_device: String,
        /// Whether the cable is the default recording device (a mistake).
        is_default_microphone: bool,
    },
}

impl From<VirtualMicStatus> for VirtualMicDto {
    fn from(status: VirtualMicStatus) -> Self {
        match status {
            VirtualMicStatus::Missing => Self::Missing,
            VirtualMicStatus::Ready {
                render_device,
                is_default_microphone,
            } => Self::Ready {
                render_device: render_device.as_str().to_owned(),
                is_default_microphone,
            },
        }
    }
}

/// A device a chain actually uses, with its name (shows which device the
/// Windows default is).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsedDeviceDto {
    /// Stable identifier.
    pub id: String,
    /// Name shown to the user (given by Windows).
    pub name: String,
}

impl From<UsedDevice> for UsedDeviceDto {
    fn from(device: UsedDevice) -> Self {
        Self {
            id: device.id.as_str().to_owned(),
            name: device.name,
        }
    }
}

/// Devices the chains of the current mode use; `null` where the chain is
/// not part of the mode or its device is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevicesInUseDto {
    /// Microphone of the voice chain.
    pub microphone: Option<UsedDeviceDto>,
    /// Output of the voice chain (the cable, or a playback device).
    pub voice_output: Option<UsedDeviceDto>,
    /// Output of the listening chain (the headphones).
    pub listen_output: Option<UsedDeviceDto>,
}

impl From<DevicesInUse> for DevicesInUseDto {
    fn from(in_use: DevicesInUse) -> Self {
        Self {
            microphone: in_use.microphone.map(Into::into),
            voice_output: in_use.voice_output.map(Into::into),
            listen_output: in_use.listen_output.map(Into::into),
        }
    }
}

/// Available devices and applications.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevicesDto {
    /// Recording endpoints.
    pub capture: Vec<DeviceDto>,
    /// Playback endpoints.
    pub render: Vec<DeviceDto>,
    /// Applications producing audio.
    pub apps: Vec<AppDto>,
    /// Whether per-application capture is supported.
    pub app_capture_supported: bool,
    /// Virtual microphone status.
    pub virtual_mic: VirtualMicDto,
    /// Devices the chains of the current mode actually use.
    pub in_use: DevicesInUseDto,
}

impl From<DevicesSnapshot> for DevicesDto {
    fn from(devices: DevicesSnapshot) -> Self {
        Self {
            capture: devices.capture.into_iter().map(Into::into).collect(),
            render: devices.render.into_iter().map(Into::into).collect(),
            apps: devices.apps.into_iter().map(Into::into).collect(),
            app_capture_supported: devices.app_capture_supported,
            virtual_mic: devices.virtual_mic.into(),
            in_use: devices.in_use.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::ports::devices::DeviceId;
    use serde_json::json;

    #[test]
    fn ready_cable_is_tagged() {
        let dto = VirtualMicDto::from(VirtualMicStatus::Ready {
            render_device: DeviceId::new("cable"),
            is_default_microphone: false,
        });
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({ "status": "ready", "renderDevice": "cable", "isDefaultMicrophone": false })
        );
    }

    #[test]
    fn devices_in_use_carry_their_names() {
        let in_use = DevicesInUse {
            microphone: Some(UsedDevice {
                id: DeviceId::new("mic"),
                name: "Headset".to_owned(),
            }),
            voice_output: None,
            listen_output: None,
        };
        assert_eq!(
            serde_json::to_value(DevicesInUseDto::from(in_use)).unwrap(),
            json!({
                "microphone": { "id": "mic", "name": "Headset" },
                "voiceOutput": null,
                "listenOutput": null
            })
        );
    }
}
