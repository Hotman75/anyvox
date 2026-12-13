//! Opening the playback client, with the fallback to another end of the
//! virtual cable when the end asked for is busy (see
//! [`crate::virtual_mic::fallback`]).

use std::time::Duration;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use wasapi::Direction;

use crate::client::{OpenedClient, open_client_raw};
use crate::error::{device_error, is_device_in_use};
use crate::virtual_mic::ends::playback_ends;
use crate::virtual_mic::fallback::{fallback_order, open_with_fallback};

/// Opens endpoint `id` for playback. When it is an end of the virtual cable
/// already in use, another end of the same cable is opened instead, and the
/// switch is logged (without any identifier or audio).
pub(super) fn open_render_client(id: &str, buffer: Duration) -> Result<OpenedClient, ErrorCode> {
    let requested = DeviceId::new(id);
    let mut fell_back_tried = false;
    let opened = open_with_fallback(
        &requested,
        |end| open_client_raw(end.as_str(), Direction::Render, buffer),
        is_device_in_use,
        |refused| {
            let order = playback_ends()
                .map(|ends| fallback_order(refused, &ends))
                .unwrap_or_default();
            fell_back_tried = !order.is_empty();
            order
        },
    )
    .map_err(|err| {
        if fell_back_tried {
            log::warn!(
                "virtual cable: playback end in use and no other end of the cable could be opened"
            );
        }
        device_error(&err)
    })?;
    if opened.fell_back {
        log::info!("virtual cable: playing into another end of the same cable");
    }
    Ok(opened.stream)
}
