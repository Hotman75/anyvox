//! Thresholds and durations used by the state machine.

use std::time::Duration;

use crate::metrics::connection_thresholds::ConnectionThresholds;
use crate::session::backoff::Backoff;

/// Every threshold of the session state machine and its supervisor.
///
/// Defaults follow the validated plan (revised on 11/12/2026 after the
/// technical spike): 2 s tail, 90 s idle and warm closures, renewal from
/// 55 min, switch on a 300 ms pause or 10 s before the deadline. The tail
/// stretches while the translation still has sound (`tail_quiet`,
/// `tail_max`), and waits longer for the first sound of a phrase
/// (`first_audio_wait`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// Audio keeps being sent at least this long after the end of speech;
    /// then, once the translation is quiet (`tail_quiet`), the stream is
    /// ended and the session goes idle.
    pub speech_tail: Duration,
    /// Past `speech_tail`, the tail goes on until the session's translated
    /// output has had no sound for this long. Unconfirmed hypothesis: the
    /// service translates only while it receives audio, so ending the
    /// stream while it still speaks cuts the end of the sentence.
    pub tail_quiet: Duration,
    /// While no translated audio with sound has come since the phrase
    /// began, the tail lasts at least this long (instead of `speech_tail`)
    /// so a short phrase whose first answer is still on its way is not cut
    /// off; never more than `tail_max`.
    pub first_audio_wait: Duration,
    /// The tail never lasts longer than this after the end of speech,
    /// sound or not: every second of silence sent is billed like speech.
    pub tail_max: Duration,
    /// An idle session (nothing sent) is closed after this long.
    pub idle_close: Duration,
    /// A session kept warm after the user switched translation off is closed
    /// after this long.
    pub warm_close: Duration,
    /// An opening session that is not ready after this long counts as a
    /// network failure.
    pub connect_timeout: Duration,
    /// While a session opens or waits to reconnect, silence is played this
    /// long, then the original voice.
    pub connect_silence: Duration,
    /// Wait between failed connections.
    pub backoff: Backoff,
    /// Age (from readiness) at which a replacement session is opened.
    pub renew_at_age: Duration,
    /// Lifetime assumed for a session when the service has not announced its
    /// end (`goAway` observed at 57 min 10 s with 50 s left).
    pub assumed_lifetime: Duration,
    /// Pause in speech on which the replacement session takes over.
    pub switch_pause: Duration,
    /// The replacement takes over at the latest this long before the
    /// deadline of the session it replaces, pause or not.
    pub switch_margin: Duration,
    /// The replaced session is closed once its translated output has had no
    /// sound for this long after the switch, provided the replacement has
    /// already produced sound (and, after a switch in a pause, see
    /// `drain_wait`).
    pub drain_quiet: Duration,
    /// Until the replacement has produced sound, the replaced session is
    /// kept this long after its last sound. After a switch made in a pause,
    /// it is also never closed on quiet before this long after the last
    /// audio sent to it: its last sentence may come that late (latency
    /// measured up to 2.1 s) while the replacement's sound waits, which may
    /// then start up to this long late, once per renewal.
    pub drain_wait: Duration,
    /// The replaced session is closed at the latest this long after the switch.
    pub drain_max: Duration,
    /// Translated audio of the replacement session held while the replaced
    /// session finishes playing; the oldest is dropped beyond this.
    pub pending_output_max: Duration,
    /// Translated samples whose magnitude never exceeds this are silence
    /// (the service sends blocks of zeros that are never activity).
    pub audible_floor: i16,
    /// A configuration change takes effect once no other change has come
    /// for this long, so a burst of changes opens a single session.
    pub config_debounce: Duration,
    /// A session asked to close still counts towards the open sessions
    /// until its closure is confirmed, or for this long at most.
    pub close_timeout: Duration,
    /// Once a session becomes ready, the audio stream is not ended before
    /// the held audio has been sent, or for this long at most.
    pub flush_max: Duration,
    /// A direction blocked by the service quota tries again at most this
    /// often (no retry loop); any other block waits for the user.
    pub quota_retry: Duration,
    /// When the connection is shown as weak or unavailable.
    pub connection: ConnectionThresholds,
    /// Most translated voice kept in memory for a file (the "speak" mode);
    /// translation stops once it is reached.
    pub recording_max: Duration,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            speech_tail: Duration::from_secs(2),
            // The service was observed sending one 250 ms block every
            // 250 ms: 750 ms is three blocks without sound in a row,
            // longer than a pause between words inside a translation, short
            // enough to keep the silence sent (and billed) small.
            tail_quiet: Duration::from_millis(750),
            // First translated audio measured up to 2.7 s after speech: a
            // short phrase ("yes", "thanks") whose answer has not come yet
            // when `speech_tail` runs out would be lost if the stream ended
            // then. 3.2 s covers that worst latency with a 500 ms margin
            // (the detector's release and two answer blocks), costing at
            // most 1.2 s more silence, and only for phrases still unanswered.
            first_audio_wait: Duration::from_millis(3_200),
            // First translated audio measured 1.6 to 2.7 s after speech;
            // the translation runs about that far behind the speech. 6 s
            // covers twice the worst latency measured while bounding the
            // silence billed per sentence to 4 s more than `speech_tail`.
            tail_max: Duration::from_secs(6),
            idle_close: Duration::from_secs(90),
            warm_close: Duration::from_secs(90),
            connect_timeout: Duration::from_secs(10),
            connect_silence: Duration::from_secs(3),
            backoff: Backoff::default(),
            renew_at_age: Duration::from_secs(55 * 60),
            assumed_lifetime: Duration::from_secs(58 * 60),
            switch_pause: Duration::from_millis(300),
            switch_margin: Duration::from_secs(10),
            drain_quiet: Duration::from_millis(300),
            drain_wait: Duration::from_secs(3),
            drain_max: Duration::from_secs(10),
            pending_output_max: Duration::from_secs(30),
            audible_floor: 32,
            config_debounce: Duration::from_millis(400),
            close_timeout: Duration::from_secs(5),
            flush_max: Duration::from_secs(3),
            quota_retry: Duration::from_secs(60),
            connection: ConnectionThresholds::default(),
            recording_max: crate::pipeline::recording::MAX_RECORDING,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renewal_happens_before_the_observed_go_away() {
        let policy = Policy::default();
        let go_away_at = Duration::from_secs(57 * 60 + 10);
        assert!(policy.renew_at_age < go_away_at);
        assert!(policy.switch_margin < policy.assumed_lifetime - policy.renew_at_age);
    }

    #[test]
    fn drain_wait_covers_the_measured_latency_within_the_limit() {
        let policy = Policy::default();
        assert!(policy.drain_wait > Duration::from_millis(2_100));
        assert!(policy.drain_wait < policy.drain_max);
    }

    #[test]
    fn adaptive_tail_covers_the_measured_latency_within_a_bound() {
        let policy = Policy::default();
        assert!(policy.tail_quiet >= Duration::from_millis(500));
        assert!(policy.tail_quiet < policy.speech_tail);
        assert!(policy.tail_max > Duration::from_millis(2_700) + policy.tail_quiet);
        assert!(policy.tail_max <= Duration::from_secs(6));
    }

    #[test]
    fn first_audio_wait_covers_the_measured_latency_within_the_limit() {
        let policy = Policy::default();
        assert!(policy.first_audio_wait > Duration::from_millis(2_700));
        assert!(policy.first_audio_wait > policy.speech_tail);
        assert!(policy.first_audio_wait <= policy.tail_max);
    }

    #[test]
    fn idle_closure_stays_under_the_documented_inactivity_limit() {
        let policy = Policy::default();
        assert!(policy.idle_close < Duration::from_secs(120));
        assert_eq!(policy.idle_close, policy.warm_close);
    }

    #[test]
    fn a_closing_session_is_forgotten_before_a_connection_times_out() {
        let policy = Policy::default();
        assert!(policy.close_timeout < policy.connect_timeout);
        assert!(policy.config_debounce >= Duration::from_millis(300));
        assert!(policy.config_debounce <= Duration::from_millis(500));
    }
}
