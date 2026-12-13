//! Virtual microphone over VB-Cable ([`VirtualMic`]).

pub(crate) mod ends;
pub(crate) mod fallback;
pub(crate) mod vb_cable;

use std::fmt;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId};
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};
use wasapi::Role;

use self::fallback::preference;
use crate::com::on_mta_thread;
use crate::devices::endpoints::{Endpoint, active, default_id, enumerator};

/// Detects VB-Cable: Anyvox plays outbound translation into the cable's
/// playback end, which the call application records as a microphone.
#[derive(Default)]
pub struct VbCableVirtualMic;

impl VbCableVirtualMic {
    /// Creates the detector.
    pub fn new() -> Self {
        Self
    }

    /// Recording end of the cable (what the call application selects as its
    /// microphone), if installed.
    pub fn capture_device(&self) -> Result<Option<DeviceId>, ErrorCode> {
        on_mta_thread(|| {
            let endpoints = active(&enumerator()?, DeviceFlow::Capture)?;
            Ok(pick(endpoints).map(|endpoint| endpoint.info.id))
        })
    }
}

impl VirtualMic for VbCableVirtualMic {
    fn status(&self) -> Result<VirtualMicStatus, ErrorCode> {
        on_mta_thread(|| {
            let enumerator = enumerator()?;
            let Some(render) = pick(active(&enumerator, DeviceFlow::Render)?) else {
                return Ok(VirtualMicStatus::Missing);
            };
            let cable_inputs: Vec<DeviceId> = active(&enumerator, DeviceFlow::Capture)?
                .into_iter()
                .filter(|endpoint| endpoint.traits.is_vb_cable())
                .map(|endpoint| endpoint.info.id)
                .collect();
            let mut is_default_microphone = false;
            for role in [Role::Console, Role::Communications] {
                if let Some(id) = default_id(&enumerator, DeviceFlow::Capture, role)? {
                    is_default_microphone |= cable_inputs.contains(&id);
                }
            }
            Ok(VirtualMicStatus::Ready {
                render_device: render.info.id,
                is_default_microphone,
            })
        })
    }
}

/// The cable endpoint to use among `endpoints`: the one with the fewest
/// channels (VB-Cable also exposes a 16-channel playback end feeding the same
/// cable), then the smallest id, so the choice is stable.
fn pick(endpoints: Vec<Endpoint>) -> Option<Endpoint> {
    endpoints
        .into_iter()
        .filter(|endpoint| endpoint.traits.is_vb_cable())
        .min_by(|a, b| preference(a.device_channels, &a.info.id, b.device_channels, &b.info.id))
}

impl fmt::Debug for VbCableVirtualMic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VbCableVirtualMic")
    }
}
