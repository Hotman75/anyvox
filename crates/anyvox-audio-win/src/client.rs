//! Opening an audio client on a fixed endpoint, in event-driven shared mode
//! with the engine converting to the stream format.

use std::thread;
use std::time::Duration;

use anyvox_core::error::ErrorCode;
use wasapi::{AudioClient, DeviceEnumerator, Direction, Handle, StreamMode, WasapiError};

use crate::error::{device_error, is_device_in_use};
use crate::format::stream_format;

/// Wait before the single retry on a briefly busy endpoint.
const BUSY_RETRY_DELAY: Duration = Duration::from_millis(100);

/// An initialised client, ready to start. Lives on the thread that opened it.
pub(crate) struct OpenedClient {
    pub(crate) client: AudioClient,
    pub(crate) event: Handle,
    /// Channels exchanged with the engine (those of the endpoint mix format).
    pub(crate) channels: usize,
    /// Size of the engine buffer, in frames.
    pub(crate) buffer_frames: usize,
    /// A capture of a playback endpoint (loopback): the engine delivers
    /// nothing while that endpoint plays nothing.
    pub(crate) loopback: bool,
}

/// Opens endpoint `id` for `direction` with an engine buffer of `buffer`.
/// A capture opened on a playback endpoint records it in loopback.
pub(crate) fn open_client(
    id: &str,
    direction: Direction,
    buffer: Duration,
) -> Result<OpenedClient, ErrorCode> {
    open_client_raw(id, direction, buffer).map_err(|err| device_error(&err))
}

/// [`open_client`] keeping the system error, for callers that act on it
/// (a busy endpoint, say). A busy endpoint is still retried once first.
pub(crate) fn open_client_raw(
    id: &str,
    direction: Direction,
    buffer: Duration,
) -> Result<OpenedClient, WasapiError> {
    match try_open(id, direction, buffer) {
        Err(err) if is_device_in_use(&err) => {
            thread::sleep(BUSY_RETRY_DELAY);
            try_open(id, direction, buffer)
        }
        result => result,
    }
}

fn try_open(id: &str, direction: Direction, buffer: Duration) -> Result<OpenedClient, WasapiError> {
    let device = DeviceEnumerator::new()?.get_device(id)?;
    let loopback = direction == Direction::Capture && device.get_direction() == Direction::Render;
    let mut client = device.get_iaudioclient()?;
    let channels = usize::from(client.get_mixformat()?.get_nchannels().max(1));
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: hundred_nanoseconds(buffer),
    };
    client.initialize_client(&stream_format(channels), direction, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let buffer_frames = client.get_buffer_size()? as usize;
    Ok(OpenedClient {
        client,
        event,
        channels,
        buffer_frames,
        loopback,
    })
}

fn hundred_nanoseconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_nanos() / 100).unwrap_or(i64::MAX)
}
