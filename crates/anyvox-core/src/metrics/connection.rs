//! Connection quality of one direction, judged from what its supervisor
//! and its chain report.
//!
//! - **Unavailable**: the direction is blocked (key, quota, budget,
//!   configuration), or [`ConnectionThresholds::unavailable_after`] attempts
//!   failed in a row without any session becoming ready. The cause of a
//!   failure is the last closure the adapter classified: no Internet when it
//!   could not reach the service at all, an unreachable service otherwise.
//! - **Weak**, with its cause (see [`WeakSigns`]): an overloaded computer, a
//!   struggling network (repeated losses included) or a late translation;
//!   shown until some time has passed without any sign.
//! - **Normal** otherwise, and whenever translation is off.
//!
//! Never cuts anything: it only publishes a quality.

use std::collections::VecDeque;
use std::time::Duration;

use crate::api::connection::{ConnectionQuality, UnavailableCause};
use crate::error::ErrorCode;
use crate::metrics::connection_thresholds::ConnectionThresholds;
use crate::metrics::weak_signs::WeakSigns;
use crate::ports::clock::Timestamp;
use crate::session::close_reason::CloseReason;
use crate::session::state::{BlockCause, SessionState};

/// Follows one direction's connection.
#[derive(Clone, Debug)]
pub struct ConnectionMonitor {
    thresholds: ConnectionThresholds,
    quality: ConnectionQuality,
    blocked: Option<BlockCause>,
    last_close: Option<CloseReason>,
    failures: u32,
    losses: VecDeque<Timestamp>,
    /// Losses reported since the last update, dated then.
    new_losses: u32,
    signs: WeakSigns,
}

impl ConnectionMonitor {
    /// A normal connection.
    pub fn new(thresholds: ConnectionThresholds) -> Self {
        Self {
            thresholds,
            quality: ConnectionQuality::Normal,
            blocked: None,
            last_close: None,
            failures: 0,
            losses: VecDeque::new(),
            new_losses: 0,
            signs: WeakSigns::default(),
        }
    }

    /// Thresholds in use.
    pub fn thresholds(&self) -> ConnectionThresholds {
        self.thresholds
    }

    /// Quality published last.
    pub fn quality(&self) -> ConnectionQuality {
        self.quality
    }

    /// The direction's session state changed.
    pub fn on_state(&mut self, state: SessionState) {
        self.blocked = match state {
            SessionState::Blocked(cause) => Some(cause),
            // A periodic attempt past a quota block: still unavailable until
            // a session becomes ready.
            SessionState::Connecting | SessionState::Backoff
                if self.blocked == Some(BlockCause::Quota) =>
            {
                self.blocked
            }
            _ => None,
        };
        match state {
            SessionState::Streaming | SessionState::Idle | SessionState::Renewing => {
                // A session is ready: the service is reachable.
                self.failures = 0;
                self.last_close = None;
            }
            SessionState::Off => {
                self.failures = 0;
                self.last_close = None;
                self.losses.clear();
                self.new_losses = 0;
                self.signs.clear();
            }
            _ => {}
        }
    }

    /// A session ended (or failed to open) without Anyvox asking.
    pub fn on_closed(&mut self, reason: CloseReason) {
        self.last_close = Some(reason);
    }

    /// The supervisor reported `code`: a connection failure counts towards
    /// unavailability; the first one since a session was ready also counts
    /// as a loss (dated at the next update), the attempts failing after it
    /// being the same outage.
    pub fn on_error(&mut self, code: ErrorCode) {
        if matches!(code, ErrorCode::Network | ErrorCode::Protocol) {
            if self.failures == 0 {
                self.new_losses = self.new_losses.saturating_add(1);
            }
            self.failures = self.failures.saturating_add(1);
        }
    }

    /// A latency measurement.
    pub fn on_latency(&mut self, latency: Duration, now: Timestamp) {
        self.signs.on_latency(latency, now, &self.thresholds);
    }

    /// Translated audio waiting to be played.
    pub fn on_backlog(&mut self, backlog: Duration, now: Timestamp) {
        self.signs.on_backlog(backlog, now, &self.thresholds);
    }

    /// Samples the output replaced by silence since it was opened, because
    /// audio was not handed over in time.
    pub fn on_stalls(&mut self, total_samples: u64, now: Timestamp) {
        self.signs.on_stalls(total_samples, now, &self.thresholds);
    }

    /// The next silences come from a device change, not from a slow
    /// computer.
    pub fn excuse_next_stall(&mut self) {
        self.signs.excuse_next_stall();
    }

    /// Duration of those silences since translation was switched on.
    pub fn stalled(&self) -> Duration {
        self.signs.stalled()
    }

    /// Chunks waiting to be sent, and the total dropped so far.
    pub fn on_sending(&mut self, queued_chunks: usize, dropped_total: u64, now: Timestamp) {
        self.signs
            .on_sending(queued_chunks, dropped_total, now, &self.thresholds);
    }

    /// Judges the quality at `now`; returns it if it changed.
    pub fn update(&mut self, now: Timestamp) -> Option<ConnectionQuality> {
        let quality = self.judge(now);
        if quality == self.quality {
            return None;
        }
        self.quality = quality;
        Some(quality)
    }

    fn date_losses(&mut self, now: Timestamp) {
        let keep = self.thresholds.reconnects.max(1) as usize;
        for _ in 0..std::mem::take(&mut self.new_losses).min(self.thresholds.reconnects.max(1)) {
            self.losses.push_back(now);
        }
        while self.losses.len() > keep {
            self.losses.pop_front();
        }
    }

    fn judge(&mut self, now: Timestamp) -> ConnectionQuality {
        self.date_losses(now);
        if let Some(cause) = self.blocked {
            return ConnectionQuality::Unavailable(self.block_cause(cause));
        }
        if self.failures >= self.thresholds.unavailable_after.max(1) {
            let cause = match self.last_close {
                Some(CloseReason::Offline) => UnavailableCause::NoInternet,
                _ => UnavailableCause::ServiceUnreachable,
            };
            return ConnectionQuality::Unavailable(cause);
        }
        let window = self.thresholds.reconnect_window;
        while self
            .losses
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) > window)
        {
            self.losses.pop_front();
        }
        let repeated = self.thresholds.reconnects > 0
            && self.losses.len() >= self.thresholds.reconnects as usize;
        self.signs
            .cause(now, repeated)
            .map_or(ConnectionQuality::Normal, ConnectionQuality::Weak)
    }

    fn block_cause(&self, cause: BlockCause) -> UnavailableCause {
        match cause {
            BlockCause::KeyMissing => UnavailableCause::KeyMissing,
            BlockCause::KeyRejected => UnavailableCause::KeyRejected,
            BlockCause::VerificationRequired => UnavailableCause::VerificationRequired,
            BlockCause::BillingStopped => UnavailableCause::BillingStopped,
            BlockCause::Quota => UnavailableCause::Quota,
            BlockCause::Budget => UnavailableCause::Budget,
            BlockCause::Configuration => match self.last_close {
                Some(CloseReason::RegionUnsupported) => UnavailableCause::RegionUnsupported,
                Some(CloseReason::ModelUnavailable) => UnavailableCause::ModelUnavailable,
                _ => UnavailableCause::LanguageUnsupported,
            },
        }
    }
}

impl Default for ConnectionMonitor {
    fn default() -> Self {
        Self::new(ConnectionThresholds::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::connection::WeakCause;

    const NETWORK: ConnectionQuality = ConnectionQuality::Weak(WeakCause::Network);
    const SLOW: ConnectionQuality = ConnectionQuality::Weak(WeakCause::Slow);

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    fn monitor() -> ConnectionMonitor {
        ConnectionMonitor::new(ConnectionThresholds::default())
    }

    #[test]
    fn slow_latency_is_weak_until_recovery() {
        let mut m = monitor();
        m.on_latency(Duration::from_secs(5), at(0));
        assert_eq!(m.update(at(0)), None, "one slow answer says nothing");
        m.on_latency(Duration::from_secs(5), at(0));
        assert_eq!(m.update(at(0)), Some(SLOW));
        assert_eq!(m.update(at(14_000)), None);
        assert_eq!(m.update(at(15_000)), Some(ConnectionQuality::Normal));
    }

    #[test]
    fn repeated_losses_are_weak_then_ready_session_resets_failures() {
        let mut m = monitor();
        for (i, ms) in [0, 10_000, 20_000].into_iter().enumerate() {
            m.on_error(ErrorCode::Network);
            if i < 2 {
                assert_eq!(m.update(at(ms)), None);
            }
            m.on_state(SessionState::Streaming);
        }
        assert_eq!(m.update(at(20_000)), Some(NETWORK));
        assert_eq!(m.update(at(141_000)), Some(ConnectionQuality::Normal));
    }

    #[test]
    fn failures_in_a_row_are_unavailable_with_their_cause() {
        let mut m = monitor();
        m.on_closed(CloseReason::Offline);
        m.on_error(ErrorCode::Network);
        m.on_closed(CloseReason::Offline);
        m.on_error(ErrorCode::Network);
        assert_eq!(
            m.update(at(500)),
            Some(ConnectionQuality::Unavailable(UnavailableCause::NoInternet))
        );
        m.on_state(SessionState::Streaming);
        assert_ne!(
            m.update(at(1_000)),
            Some(ConnectionQuality::Unavailable(UnavailableCause::NoInternet))
        );

        let mut m = monitor();
        m.on_closed(CloseReason::ServiceUnavailable);
        m.on_error(ErrorCode::Network);
        m.on_error(ErrorCode::Network);
        assert_eq!(
            m.update(at(500)),
            Some(ConnectionQuality::Unavailable(
                UnavailableCause::ServiceUnreachable
            ))
        );
    }

    #[test]
    fn blocks_give_their_cause() {
        let cases = [
            (None, BlockCause::KeyMissing, UnavailableCause::KeyMissing),
            (None, BlockCause::KeyRejected, UnavailableCause::KeyRejected),
            (
                None,
                BlockCause::VerificationRequired,
                UnavailableCause::VerificationRequired,
            ),
            (
                None,
                BlockCause::BillingStopped,
                UnavailableCause::BillingStopped,
            ),
            (None, BlockCause::Quota, UnavailableCause::Quota),
            (None, BlockCause::Budget, UnavailableCause::Budget),
            (
                Some(CloseReason::RegionUnsupported),
                BlockCause::Configuration,
                UnavailableCause::RegionUnsupported,
            ),
            (
                Some(CloseReason::ModelUnavailable),
                BlockCause::Configuration,
                UnavailableCause::ModelUnavailable,
            ),
            (
                Some(CloseReason::Configuration),
                BlockCause::Configuration,
                UnavailableCause::LanguageUnsupported,
            ),
        ];
        for (closed, block, cause) in cases {
            let mut m = monitor();
            if let Some(reason) = closed {
                m.on_closed(reason);
            }
            m.on_state(SessionState::Blocked(block));
            assert_eq!(
                m.update(at(0)),
                Some(ConnectionQuality::Unavailable(cause)),
                "{block:?}"
            );
            m.on_state(SessionState::Off);
            assert_eq!(m.update(at(10)), Some(ConnectionQuality::Normal));
        }
    }

    #[test]
    fn piling_or_dropped_audio_is_weak() {
        let mut m = monitor();
        m.on_sending(3, 0, at(0));
        assert_eq!(m.update(at(0)), None);
        m.on_sending(11, 0, at(10));
        assert_eq!(m.update(at(10)), Some(NETWORK));
        let mut m = monitor();
        m.on_sending(0, 2, at(0));
        assert_eq!(m.update(at(0)), Some(NETWORK));
        let mut m = monitor();
        m.on_backlog(Duration::from_secs(5), at(0));
        assert_eq!(m.update(at(0)), None);
        m.on_backlog(Duration::from_secs(5), at(3_000));
        assert_eq!(m.update(at(3_000)), Some(SLOW));
    }
}
