//! Translation session port: a connector opens sessions, each split into a
//! sending half and a receiving half.
//!
//! Opening never blocks: progress and failures arrive as [`SessionEvent`]s,
//! so the core stays independent of any async runtime.

use std::fmt;
use std::time::Duration;

use crate::config::languages::LanguageCode;
use crate::config::voices::VoiceChoice;
use crate::metrics::usage::TokenUsage;
use crate::ports::notify::Notify;
use crate::session::close_reason::CloseReason;
use crate::text::fragment::TextFragment;

/// Parameters fixed for the whole life of a session. Changing any of them
/// means opening a new session.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionConfig {
    /// Language to translate into.
    pub target_language: LanguageCode,
    /// Voice of the translated speech.
    pub voice: VoiceChoice,
}

/// Something that happened on a session, in arrival order.
#[derive(Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Setup acknowledged: audio may now be sent.
    Ready,
    /// Translated audio: PCM16 mono at 24 kHz. Blocks of zeros are passed on
    /// as received; the core decides what counts as activity.
    Audio(Vec<i16>),
    /// A piece of the words spoken, or of their translation. It usually
    /// comes about a second before the matching audio.
    Text(TextFragment),
    /// The service announced the end of the session within `time_left`.
    GoAway {
        /// Time before the service closes the session.
        time_left: Duration,
    },
    /// Usage reported by the service, normalised by the adapter to running
    /// totals for this session.
    Usage(TokenUsage),
    /// The session ended. No event follows.
    Closed(CloseReason),
}

impl fmt::Debug for SessionEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ready => f.write_str("Ready"),
            Self::Audio(samples) => f
                .debug_struct("Audio")
                .field("samples", &samples.len())
                .finish(),
            Self::Text(fragment) => f.debug_tuple("Text").field(fragment).finish(),
            Self::GoAway { time_left } => f
                .debug_struct("GoAway")
                .field("time_left", time_left)
                .finish(),
            Self::Usage(usage) => f.debug_tuple("Usage").field(usage).finish(),
            Self::Closed(reason) => f.debug_tuple("Closed").field(reason).finish(),
        }
    }
}

/// Why audio could not be handed to a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SendError {
    /// Setup not acknowledged yet ([`SessionEvent::Ready`] not received).
    NotReady,
    /// The adapter's outgoing queue is full; the chunk was not taken.
    Full,
    /// The session is closed.
    Closed,
}

/// Sending half of a session.
pub trait SessionTx: Send {
    /// Queues PCM16 mono samples at 16 kHz for sending. Never blocks.
    fn send_audio(&mut self, pcm: &[i16]) -> Result<(), SendError>;

    /// Tells the service the current audio stream has ended (end of speech),
    /// so it flushes the utterance in progress. Never blocks. Sending audio
    /// afterwards starts a new stream on the same session.
    fn end_audio_stream(&mut self) -> Result<(), SendError>;

    /// Closes the session cleanly. Further sends fail with [`SendError::Closed`];
    /// the receiving half then yields [`SessionEvent::Closed`] with
    /// [`CloseReason::Local`].
    fn close(&mut self);
}

/// Receiving half of a session.
pub trait SessionRx: Send {
    /// Next pending event, if any. Never blocks.
    fn try_recv(&mut self) -> Option<SessionEvent>;

    /// Registers the callback invoked when an event becomes pending.
    fn set_notify(&mut self, notify: Notify);

    /// Translated audio blocks the adapter dropped so far because its
    /// receive queue was full (a running total for this session). Adapters
    /// that never drop keep the default.
    fn dropped_audio(&self) -> u64 {
        0
    }
}

/// Both halves of a newly opened session.
pub struct SessionPair {
    /// Sending half.
    pub tx: Box<dyn SessionTx>,
    /// Receiving half.
    pub rx: Box<dyn SessionRx>,
}

impl fmt::Debug for SessionPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionPair")
    }
}

/// Factory of translation sessions.
///
/// The connector reads the API key from the
/// [`SecretStore`](crate::ports::secrets::SecretStore) on every `open`; the
/// key never goes through the core. A missing key ends the session with
/// [`CloseReason::KeyMissing`], a refused one with [`CloseReason::KeyRejected`].
/// Storing a new key (`SetApiKey`) therefore lifts `Blocked(KeyMissing)` and
/// `Blocked(KeyRejected)`: the next `open` uses it.
pub trait TranslationConnector: Send + Sync {
    /// Starts opening a session with `config` and returns at once. The
    /// receiving half yields [`SessionEvent::Ready`] once audio may be sent,
    /// or [`SessionEvent::Closed`] if opening failed.
    fn open(&self, config: &SessionConfig) -> SessionPair;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_audio() {
        let text = format!("{:?}", SessionEvent::Audio(vec![12_345, -12_345]));
        assert!(!text.contains("12345"));
        assert!(text.contains("samples: 2"));
    }
}
