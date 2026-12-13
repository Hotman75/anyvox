//! What a direction's source stream is opened on: a capture device (the
//! microphone) or an application (the call, inbound).

use crate::ports::app_audio::AppId;
use crate::ports::devices::DeviceId;

/// Endpoint of a direction's source stream.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SourceTarget {
    /// A capture device.
    Device(DeviceId),
    /// Everything an application plays.
    App(AppId),
}
