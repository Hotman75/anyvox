//! One audio stream the engine keeps open on a chosen endpoint.
//!
//! The slot remembers which endpoint it targets, reopens the stream when the
//! target changes, drops it when the adapter gives up on it
//! ([`StreamState::Failed`]) and reports each error once until the stream
//! works again. Adapters reattach on their own while
//! [`StreamState::Recovering`]: the slot leaves such streams alone.

use std::fmt;

use crate::error::ErrorCode;
use crate::ports::devices::DeviceId;
use crate::ports::stream_health::{StreamHealth, StreamState};

/// A stream (`dyn AudioSource` or `dyn AudioSink`) and its endpoint
/// (a device by default; any identifier, such as a source that is either a
/// device or an application).
pub struct StreamSlot<T: ?Sized, Id = DeviceId> {
    target: Option<Id>,
    stream: Option<Box<T>>,
    reported: Option<ErrorCode>,
}

impl<T: ?Sized, Id: Clone + PartialEq> StreamSlot<T, Id> {
    /// An empty slot targeting nothing.
    pub fn new() -> Self {
        Self {
            target: None,
            stream: None,
            reported: None,
        }
    }

    /// The open stream, if any.
    pub fn stream(&mut self) -> Option<&mut T> {
        self.stream.as_deref_mut()
    }

    /// Whether a stream is open.
    pub fn is_open(&self) -> bool {
        self.stream.is_some()
    }

    /// Endpoint the open stream runs on.
    pub fn target(&self) -> Option<&Id> {
        self.target.as_ref()
    }

    /// Points the slot at `target`, opening a stream with `open` when it is
    /// not already open there. `missing` is the error reported when there
    /// is no target and no error was reported since the last stream worked. Returns whether a new stream was opened and the error
    /// to report, if it is new.
    pub fn sync(
        &mut self,
        target: Option<&Id>,
        missing: ErrorCode,
        open: impl FnOnce(&Id) -> Result<Box<T>, ErrorCode>,
    ) -> (bool, Option<ErrorCode>) {
        if self.stream.is_some() && self.target.as_ref() == target {
            return (false, None);
        }
        self.stream = None;
        self.target = None;
        let Some(target) = target else {
            // A stream just lost keeps its own, more precise, error.
            let error = if self.reported.is_none() {
                self.report(missing)
            } else {
                None
            };
            return (false, error);
        };
        match open(target) {
            Ok(stream) => {
                self.stream = Some(stream);
                self.target = Some(target.clone());
                self.reported = None;
                (true, None)
            }
            Err(code) => (false, self.report(code)),
        }
    }

    /// Drops the stream if its adapter gave up on it; returns the error to
    /// report, if it is new.
    pub fn check(&mut self, health: impl Fn(&T) -> StreamHealth) -> Option<ErrorCode> {
        let state = health(self.stream.as_deref()?).state;
        let StreamState::Failed(code) = state else {
            return None;
        };
        self.stream = None;
        self.target = None;
        self.report(code)
    }

    /// Forgets the error already reported, so the next one is reported even
    /// if it is the same (the endpoint changed meaning, e.g. with the mode).
    pub fn forget_reported(&mut self) {
        self.reported = None;
    }

    /// Closes the stream.
    pub fn close(&mut self) {
        self.stream = None;
        self.target = None;
    }

    fn report(&mut self, code: ErrorCode) -> Option<ErrorCode> {
        if self.reported == Some(code) {
            return None;
        }
        self.reported = Some(code);
        Some(code)
    }
}

impl<T: ?Sized, Id: Clone + PartialEq> Default for StreamSlot<T, Id> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: ?Sized, Id: fmt::Debug> fmt::Debug for StreamSlot<T, Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamSlot")
            .field("target", &self.target)
            .field("open", &self.stream.is_some())
            .field("reported", &self.reported)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Stream(StreamState);

    fn health(stream: &Stream) -> StreamHealth {
        StreamHealth {
            state: stream.0,
            glitched_samples: 0,
        }
    }

    #[test]
    fn opens_once_per_target_and_reports_errors_once() {
        let mut slot: StreamSlot<Stream> = StreamSlot::new();
        let mic = DeviceId::new("mic");
        let (opened, error) = slot.sync(None, ErrorCode::DeviceNotFound, |_| unreachable!());
        assert!(!opened);
        assert_eq!(error, Some(ErrorCode::DeviceNotFound));
        let (_, error) = slot.sync(None, ErrorCode::DeviceNotFound, |_| unreachable!());
        assert_eq!(error, None, "reported once");

        let (opened, _) = slot.sync(Some(&mic), ErrorCode::DeviceNotFound, |_| {
            Ok(Box::new(Stream(StreamState::Running)))
        });
        assert!(opened);
        let (opened, _) = slot.sync(Some(&mic), ErrorCode::DeviceNotFound, |_| unreachable!());
        assert!(!opened, "already open on that endpoint");
        assert_eq!(slot.target(), Some(&mic));
    }

    #[test]
    fn drops_failed_streams_but_keeps_recovering_ones() {
        let mut slot: StreamSlot<Stream> = StreamSlot::new();
        let mic = DeviceId::new("mic");
        slot.sync(Some(&mic), ErrorCode::DeviceNotFound, |_| {
            Ok(Box::new(Stream(StreamState::Recovering)))
        });
        assert_eq!(slot.check(health), None);
        assert!(slot.is_open());
        if let Some(stream) = slot.stream() {
            stream.0 = StreamState::Failed(ErrorCode::DeviceLost);
        }
        assert_eq!(slot.check(health), Some(ErrorCode::DeviceLost));
        assert!(!slot.is_open());
    }
}
