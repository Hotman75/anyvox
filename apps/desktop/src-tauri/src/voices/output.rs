//! Where previews are played.

use anyvox_audio_win::EndpointRender;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::sink::AudioSink;

/// Opens a playback endpoint for the time of one preview.
pub trait PreviewOutput: Send + Sync {
    /// Opens `device`; dropping the sink closes it.
    fn open(&self, device: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode>;
}

/// The system's playback endpoints.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemOutput;

impl PreviewOutput for SystemOutput {
    fn open(&self, device: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode> {
        Ok(Box::new(EndpointRender::open(device)?))
    }
}
