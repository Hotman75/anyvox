//! The cable's playback ends present on the system. Runs on an MTA thread.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceFlow;

use super::fallback::CableEnd;
use crate::devices::endpoints::{active, enumerator};

/// Active playback endpoints of VB-Cable, recognised by their driver.
pub(crate) fn playback_ends() -> Result<Vec<CableEnd>, ErrorCode> {
    Ok(active(&enumerator()?, DeviceFlow::Render)?
        .into_iter()
        .filter(|endpoint| endpoint.traits.is_vb_cable())
        .map(|endpoint| CableEnd {
            id: endpoint.info.id,
            channels: endpoint.device_channels,
        })
        .collect())
}
