//! A session a [`Supervisor`](crate::session::supervisor::Supervisor) opened:
//! its two halves, the usage it last reported, and what is still owed to it
//! (closing, the end of its audio stream).

use crate::metrics::usage::TokenUsage;
use crate::ports::translation::{SendError, SessionPair};
use crate::session::id::SessionId;

/// An open session and the usage it last reported.
pub(crate) struct OpenSession {
    pub(crate) id: SessionId,
    pub(crate) pair: SessionPair,
    usage: TokenUsage,
    /// Asked to close; kept until its end is reported.
    pub(crate) closing: bool,
    /// The end of the audio stream was refused by a full queue: retried on
    /// every poll until taken.
    pub(crate) end_pending: bool,
    /// Audio blocks the adapter reported dropped, as last read.
    dropped_seen: u64,
}

impl OpenSession {
    /// A session just opened.
    pub(crate) fn new(id: SessionId, pair: SessionPair) -> Self {
        Self {
            id,
            pair,
            usage: TokenUsage::default(),
            closing: false,
            end_pending: false,
            dropped_seen: 0,
        }
    }

    /// Audio blocks dropped by the adapter since the last call.
    pub(crate) fn take_dropped(&mut self) -> u64 {
        let total = self.pair.rx.dropped_audio();
        let delta = total.saturating_sub(self.dropped_seen);
        self.dropped_seen = total;
        delta
    }

    /// Tokens used since the previous report, given the session's running
    /// `totals`.
    pub(crate) fn usage_delta(&mut self, totals: TokenUsage) -> TokenUsage {
        let delta = TokenUsage {
            input_tokens: totals.input_tokens.saturating_sub(self.usage.input_tokens),
            output_tokens: totals
                .output_tokens
                .saturating_sub(self.usage.output_tokens),
        };
        self.usage = totals;
        delta
    }

    /// Ends the audio stream; a full queue keeps the end pending
    /// ([`OpenSession::end_pending`]), retried by the supervisor on every
    /// poll; any other refusal means the session is already gone.
    pub(crate) fn end_stream(&mut self) {
        self.end_pending = self.pair.tx.end_audio_stream() == Err(SendError::Full);
    }

    /// Asks the session to close; nothing more is owed to it.
    pub(crate) fn close(&mut self) {
        self.closing = true;
        self.end_pending = false;
        self.pair.tx.close();
    }
}
