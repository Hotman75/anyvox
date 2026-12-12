//! Sending half: hands audio to the task through a bounded queue.

use std::sync::Arc;

use anyvox_core::ports::translation::{SendError, SessionTx};
use tokio::sync::mpsc::Sender;
use tokio::sync::mpsc::error::TrySendError;

use crate::session::shared::{Phase, Shared};

/// What the task sends next.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Outgoing {
    /// PCM16 mono at 16 kHz.
    Audio(Vec<i16>),
    /// `audioStreamEnd`.
    StreamEnd,
}

impl std::fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Audio(samples) => write!(f, "Audio({} samples)", samples.len()),
            Self::StreamEnd => f.write_str("StreamEnd"),
        }
    }
}

/// [`SessionTx`] of a Gemini session. Dropping it closes the session.
#[derive(Debug)]
pub(crate) struct GeminiSessionTx {
    shared: Arc<Shared>,
    queue: Sender<Outgoing>,
}

impl GeminiSessionTx {
    pub(crate) fn new(shared: Arc<Shared>, queue: Sender<Outgoing>) -> Self {
        Self { shared, queue }
    }

    /// Whether the session takes audio now.
    fn check(&self) -> Result<(), SendError> {
        if self.shared.close_requested() {
            return Err(SendError::Closed);
        }
        match self.shared.phase() {
            Phase::Connecting => Err(SendError::NotReady),
            Phase::Closed => Err(SendError::Closed),
            Phase::Ready => Ok(()),
        }
    }

    fn enqueue(&self, message: Outgoing) -> Result<(), SendError> {
        self.check()?;
        self.queue.try_send(message).map_err(|error| match error {
            TrySendError::Full(_) => SendError::Full,
            TrySendError::Closed(_) => SendError::Closed,
        })
    }
}

impl SessionTx for GeminiSessionTx {
    fn send_audio(&mut self, pcm: &[i16]) -> Result<(), SendError> {
        if pcm.is_empty() {
            return self.check();
        }
        self.enqueue(Outgoing::Audio(pcm.to_vec()))
    }

    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        self.enqueue(Outgoing::StreamEnd)
    }

    fn close(&mut self) {
        self.shared.request_close();
    }
}

impl Drop for GeminiSessionTx {
    fn drop(&mut self) {
        self.shared.request_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::session::close_reason::CloseReason;

    #[test]
    fn send_follows_the_phase_and_the_queue() {
        let shared = Arc::new(Shared::new(1));
        let (queue, mut receiver) = tokio::sync::mpsc::channel(1);
        let mut tx = GeminiSessionTx::new(Arc::clone(&shared), queue);
        assert_eq!(tx.send_audio(&[1]), Err(SendError::NotReady));
        shared.set_ready();
        assert_eq!(tx.send_audio(&[1]), Ok(()));
        assert_eq!(tx.send_audio(&[2]), Err(SendError::Full));
        assert_eq!(receiver.try_recv(), Ok(Outgoing::Audio(vec![1])));
        assert_eq!(tx.end_audio_stream(), Ok(()));
        tx.close();
        assert_eq!(tx.send_audio(&[3]), Err(SendError::Closed));
        assert!(shared.close_requested());
        shared.finish(CloseReason::Local);
        assert_eq!(tx.end_audio_stream(), Err(SendError::Closed));
    }
}
