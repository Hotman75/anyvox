//! Signs that translation goes on but struggles, kept apart by cause so the
//! message shown points at the right culprit:
//!
//! - **overloaded**: the output ran dry because this computer woke the audio
//!   up too late ([`StallTracker`]), whatever the network does;
//! - **network**: audio piling up before the service, or dropped;
//! - **slow**: the translation comes late (several slow answers in a row, or
//!   a playback backlog that lasts) with no sign of where the delay is from.
//!
//! A single slow answer is not a sign: the next normal one would contradict
//! it at once.

use std::time::Duration;

use crate::api::connection::WeakCause;
use crate::metrics::connection_thresholds::ConnectionThresholds;
use crate::metrics::stall_tracker::StallTracker;
use crate::ports::clock::Timestamp;

/// Recent signs of one direction.
#[derive(Clone, Debug, Default)]
pub struct WeakSigns {
    stalls: StallTracker,
    overloaded_until: Option<Timestamp>,
    network_until: Option<Timestamp>,
    slow_until: Option<Timestamp>,
    slow_answers: u32,
    backlog_since: Option<Timestamp>,
    dropped_outgoing: u64,
}

impl WeakSigns {
    /// A latency measurement: slow ones in a row are a sign, a normal one
    /// takes it back.
    pub fn on_latency(&mut self, latency: Duration, now: Timestamp, limits: &ConnectionThresholds) {
        if latency <= limits.slow_latency {
            self.slow_answers = 0;
            self.slow_until = None;
            return;
        }
        self.slow_answers = self.slow_answers.saturating_add(1);
        if self.slow_answers >= limits.slow_answers {
            self.slow_until = Some(now + limits.recovery);
        }
    }

    /// Translated audio waiting to be played.
    pub fn on_backlog(&mut self, backlog: Duration, now: Timestamp, limits: &ConnectionThresholds) {
        if backlog <= limits.max_backlog {
            self.backlog_since = None;
            return;
        }
        let since = *self.backlog_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= limits.backlog_lasting {
            let until = now + limits.backlog_recovery;
            self.slow_until = Some(self.slow_until.map_or(until, |known| known.max(until)));
        }
    }

    /// Chunks waiting to be sent, and the total dropped so far.
    pub fn on_sending(
        &mut self,
        queued_chunks: usize,
        dropped_total: u64,
        now: Timestamp,
        limits: &ConnectionThresholds,
    ) {
        if queued_chunks > limits.max_queued_chunks || dropped_total > self.dropped_outgoing {
            self.network_until = Some(now + limits.recovery);
        }
        self.dropped_outgoing = dropped_total;
    }

    /// Samples the output replaced by silence since it was opened.
    pub fn on_stalls(&mut self, total_samples: u64, now: Timestamp, limits: &ConnectionThresholds) {
        if self.stalls.on_total(total_samples, now) {
            self.overloaded_until = Some(now + limits.recovery);
        }
    }

    /// The next holes come from a device change, not from a slow computer.
    pub fn excuse_next_stall(&mut self) {
        self.stalls.excuse_next();
    }

    /// Duration of the holes counted since the last [`Self::clear`].
    pub fn stalled(&self) -> Duration {
        self.stalls.total()
    }

    /// Forgets every sign: translation is off.
    pub fn clear(&mut self) {
        *self = Self {
            dropped_outgoing: self.dropped_outgoing,
            ..Self::default()
        };
    }

    /// The cause to show at `now`. An overloaded computer also delays what
    /// is sent and played: it comes first. `losses`: the connection was lost
    /// repeatedly.
    pub fn cause(&self, now: Timestamp, losses: bool) -> Option<WeakCause> {
        let lasting = |until: Option<Timestamp>| until.is_some_and(|until| now < until);
        if lasting(self.overloaded_until) {
            Some(WeakCause::Overloaded)
        } else if losses || lasting(self.network_until) {
            Some(WeakCause::Network)
        } else if lasting(self.slow_until) {
            Some(WeakCause::Slow)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::INTERNAL_SAMPLE_RATE;

    const SLOW: Duration = Duration::from_secs(5);

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    fn limits() -> ConnectionThresholds {
        ConnectionThresholds::default()
    }

    #[test]
    fn one_slow_answer_is_no_sign_two_in_a_row_are() {
        let mut signs = WeakSigns::default();
        signs.on_latency(SLOW, at(0), &limits());
        assert_eq!(signs.cause(at(0), false), None);
        signs.on_latency(Duration::from_secs(2), at(5_000), &limits());
        signs.on_latency(SLOW, at(10_000), &limits());
        assert_eq!(signs.cause(at(10_000), false), None);
        signs.on_latency(SLOW, at(15_000), &limits());
        assert_eq!(signs.cause(at(15_000), false), Some(WeakCause::Slow));
        signs.on_latency(Duration::from_secs(2), at(16_000), &limits());
        assert_eq!(signs.cause(at(16_000), false), None, "taken back at once");
    }

    #[test]
    fn only_a_lasting_backlog_is_slow() {
        let mut signs = WeakSigns::default();
        signs.on_backlog(SLOW, at(0), &limits());
        signs.on_backlog(SLOW, at(2_900), &limits());
        assert_eq!(signs.cause(at(2_900), false), None);
        signs.on_backlog(SLOW, at(3_000), &limits());
        assert_eq!(signs.cause(at(3_000), false), Some(WeakCause::Slow));
        signs.on_backlog(Duration::ZERO, at(3_010), &limits());
        assert_eq!(signs.cause(at(8_010), false), None);
    }

    #[test]
    fn the_computer_comes_before_the_network_before_slowness() {
        let mut signs = WeakSigns::default();
        signs.on_latency(SLOW, at(0), &limits());
        signs.on_latency(SLOW, at(0), &limits());
        signs.on_sending(11, 0, at(0), &limits());
        assert_eq!(signs.cause(at(0), false), Some(WeakCause::Network));
        signs.on_stalls(0, at(0), &limits());
        signs.on_stalls(u64::from(INTERNAL_SAMPLE_RATE), at(10), &limits());
        assert_eq!(signs.cause(at(10), true), Some(WeakCause::Overloaded));
        assert_eq!(signs.stalled(), Duration::from_secs(1));
        signs.clear();
        assert_eq!(signs.cause(at(20), false), None);
        assert_eq!(signs.stalled(), Duration::ZERO);
    }

    #[test]
    fn chunks_dropped_before_are_not_counted_again_once_cleared() {
        let mut signs = WeakSigns::default();
        signs.on_sending(0, 2, at(0), &limits());
        assert_eq!(signs.cause(at(0), false), Some(WeakCause::Network));
        signs.clear();
        signs.on_sending(0, 2, at(10), &limits());
        assert_eq!(signs.cause(at(10), false), None);
    }
}
