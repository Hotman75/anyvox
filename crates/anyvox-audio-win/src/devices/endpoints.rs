//! Enumeration of active endpoints. Runs on an MTA thread.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceInfo};
use wasapi::{Device, DeviceEnumerator, Direction, Role};
use windows::Win32::Foundation::ERROR_NOT_FOUND;

use super::classify::{NodeTraits, kind_of};
use super::properties::{ENUMERATOR_NAME, MATCHING_DEVICE_ID, read_text};
use crate::error::device_error;

/// One active endpoint with what the adapters need beyond [`DeviceInfo`].
#[derive(Debug, Clone)]
pub(crate) struct Endpoint {
    pub(crate) info: DeviceInfo,
    pub(crate) traits: NodeTraits,
    /// Channels of the endpoint's own device format, when known.
    pub(crate) device_channels: Option<u16>,
}

/// Opens the system enumerator.
pub(crate) fn enumerator() -> Result<DeviceEnumerator, ErrorCode> {
    DeviceEnumerator::new().map_err(|err| device_error(&err))
}

/// Active endpoints of `flow`, the default for the console role marked.
pub(crate) fn active(
    enumerator: &DeviceEnumerator,
    flow: DeviceFlow,
) -> Result<Vec<Endpoint>, ErrorCode> {
    let default = default_id(enumerator, flow, Role::Console)?;
    let collection = enumerator
        .get_device_collection(direction(flow))
        .map_err(|err| device_error(&err))?;
    let count = collection
        .get_nbr_devices()
        .map_err(|err| device_error(&err))?;
    let mut endpoints = Vec::with_capacity(count as usize);
    for index in 0..count {
        let device = collection
            .get_device_at_index(index)
            .map_err(|err| device_error(&err))?;
        // An endpoint removed during the enumeration is simply skipped.
        if let Some(endpoint) = describe(&device, flow, default.as_ref()) {
            endpoints.push(endpoint);
        }
    }
    Ok(endpoints)
}

/// Identifier of the default endpoint of `flow` for `role`, if any.
pub(crate) fn default_id(
    enumerator: &DeviceEnumerator,
    flow: DeviceFlow,
    role: Role,
) -> Result<Option<DeviceId>, ErrorCode> {
    match enumerator.get_default_device_for_role(direction(flow), role) {
        Ok(device) => device
            .get_id()
            .map(|id| Some(DeviceId::new(id)))
            .map_err(|err| device_error(&err)),
        Err(wasapi::WasapiError::Windows(err)) if err.code() == ERROR_NOT_FOUND.to_hresult() => {
            Ok(None)
        }
        Err(err) => Err(device_error(&err)),
    }
}

fn describe(device: &Device, flow: DeviceFlow, default: Option<&DeviceId>) -> Option<Endpoint> {
    let id = DeviceId::new(device.get_id().ok()?);
    let name = device
        .get_friendlyname()
        .unwrap_or_else(|_| id.as_str().to_owned());
    let traits = NodeTraits {
        matching_id: read_text(device.as_immdevice(), &MATCHING_DEVICE_ID),
        enumerator: read_text(device.as_immdevice(), &ENUMERATOR_NAME),
    };
    let device_channels = device.get_device_format().ok().map(|f| f.get_nchannels());
    Some(Endpoint {
        info: DeviceInfo {
            is_default: default == Some(&id),
            kind: kind_of(&traits),
            id,
            name,
            flow,
        },
        traits,
        device_channels,
    })
}

fn direction(flow: DeviceFlow) -> Direction {
    match flow {
        DeviceFlow::Capture => Direction::Capture,
        DeviceFlow::Render => Direction::Render,
    }
}
