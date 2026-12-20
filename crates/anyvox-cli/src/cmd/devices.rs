//! `devices`: lists audio endpoints and the virtual cable status.

use anyvox_audio_win::{VbCableVirtualMic, WasapiDeviceCatalog};
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow, DeviceKind};
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};

use crate::cmd::CommandError;
use crate::console;

/// Prints capture and playback endpoints, then the virtual cable.
pub fn run() -> Result<(), CommandError> {
    let catalog = WasapiDeviceCatalog::new()?;
    for (title, flow) in [
        ("Recording", DeviceFlow::Capture),
        ("Playback", DeviceFlow::Render),
    ] {
        console::out(format_args!("{title} endpoints:"));
        for device in catalog.list(flow)? {
            let default = if device.is_default { "*" } else { " " };
            let kind = match device.kind {
                DeviceKind::Physical => "",
                DeviceKind::Virtual => " [virtual]",
                DeviceKind::Software => " [software]",
            };
            console::out(format_args!(
                "  {default} {}{kind}  ({})",
                device.name, device.id
            ));
        }
    }
    let cable = VbCableVirtualMic::new();
    match cable.status()? {
        VirtualMicStatus::Missing => console::out(format_args!("Virtual cable: not installed")),
        VirtualMicStatus::Ready {
            render_device,
            is_default_microphone,
        } => {
            console::out(format_args!("Virtual cable: playback end {render_device}"));
            if let Some(capture) = cable.capture_device()? {
                console::out(format_args!("               recording end {capture}"));
            }
            if is_default_microphone {
                console::out(format_args!(
                    "               warning: it is the default microphone"
                ));
            }
        }
    }
    Ok(())
}
