//! Thresholds and durations used by the state machine.

use std::time::Duration;

use crate::metrics::connection_thresholds::ConnectionThresholds;
use crate::session::backoff::Backoff;

/// With continuous sending, the stream is ended once no translated audio
/// with sound has come for this long (music or noise without speech): the
/// service is not paid to translate nothing. The stream opens again on the
/// next speech.
pub const CONTINUOUS_SILENCE_MAX: Duration = Duration::from_secs(5 * 60);

/// A session that has been sent nothing for this long is closed locally,
/// before the service closes it on its own after 120 s without audio:
/// nothing is ever sent just to keep it open (silence is billed like
/// speech). This covers the user's pause too: paused longer, the sessions
/// close without an error and the next speech opens a new one.
pub const INACTIVITY_CLOSE: Duration = Duration::from_secs(90);

/// Every threshold of the session state machine and its supervisor.
///
/// Defaults follow the validated plan (revised on 11/12/2026 after the
/// technical spike, then on 14/12/2026 for the audio quality): 2 s tail,
/// 90 s idle closure, renewal from 55 min, switch on a 300 ms
/// pause or 10 s before the deadline. The tail stretches while the
/// translation still has sound (`tail_quiet`, `tail_max`), and waits
/// longer for the first sound of a phrase (`first_audio_wait`). Measured:
/// the service says only as much as it is sent, so the stream is never
/// ended while the translation is audible, within `tail_max`.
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
    /// A safeguard against a translation that never falls quiet.
    pub tail_max: Duration,
    /// With continuous sending (the "listen" mode, see
    /// [`SendGating::Continuous`]), the stream is ended only once nobody
    /// has spoken for this long (since the end of speech or the switch
    /// on), and the translation has been quiet for `tail_quiet`.
    ///
    /// [`SendGating::Continuous`]: crate::pipeline::send_gating::SendGating::Continuous
    pub continuous_idle: Duration,
    /// With continuous sending, the stream is ended once no translated
    /// audio with sound has come for this long, speech detected or not
    /// (see [`CONTINUOUS_SILENCE_MAX`]). Speech then opens a stream as
    /// when sending speech only (ended after its tail), and continuous
    /// sending resumes only once a speech begun after that is translated
    /// with sound: detections without translation (music, noise), however
    /// long, do not bring it back.
    pub continuous_silence_max: Duration,
    /// An idle session (nothing sent) is closed after this long (see
    /// [`INACTIVITY_CLOSE`]).
    pub idle_close: Duration,
    /// Translation is switched off once nothing has been heard for this
    /// long, in any active direction (forgotten on after a call).
    pub idle_stop: Duration,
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
    /// Before the replacement has produced sound, the replaced session is
    /// closed only once its translated output has had no sound for this long
    /// after the switch (and, after a switch in a pause, see `drain_wait`).
    /// Until then a replaced session whose stream was open is sent silence
    /// at real time (it says only as much as it is sent), then its stream
    /// is ended.
    pub drain_quiet: Duration,
    /// Once the replacement has produced sound (waiting behind the replaced
    /// session's), the replaced session's quiet needs only this long: the
    /// replacement's translation is held meanwhile, so this quiet is heard
    /// as a gap in the output. Longer than the pauses the model makes in
    /// the middle of a translation (over 750 ms): a gap is better than a
    /// cut, and nothing of the replacement is lost meanwhile.
    pub drain_successor_quiet: Duration,
    /// Until the replacement has produced sound, the replaced session is
    /// kept this long after its last sound. After a switch made in a pause,
    /// it is also never closed on quiet before this long after the last
    /// audio sent to it: its last sentence may come that late (latency
    /// measured up to 2.1 s) while the replacement's sound waits, which may
    /// then start up to this long late, once per renewal.
    pub drain_wait: Duration,
    /// The replaced session is closed at the latest this long after the switch.
    pub drain_max: Duration,
    /// The replaced session is closed at the latest this long before its
    /// deadline, so that the service never cuts it (which would count as a
    /// connection failure).
    pub drain_deadline_margin: Duration,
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
    /// Fastest pace of the audio held while a session opened, once it is
    /// ready, as a multiple of real time (see
    /// [`UplinkConfig::burst_factor`]).
    ///
    /// [`UplinkConfig::burst_factor`]: crate::pipeline::uplink::UplinkConfig::burst_factor
    pub burst_factor: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            speech_tail: Duration::from_secs(2),
            // 750 ms until 14/12/2026: a pause inside the translation
            // (the model waits for more audio) ended the stream and lost
            // the end. 2 s of quiet is eight 250 ms blocks without sound;
            // the silence billed is accepted.
            tail_quiet: Duration::from_secs(2),
            // First translated audio measured up to 2.7 s after speech: a
            // short phrase ("yes", "thanks") whose answer has not come yet
            // when `speech_tail` runs out would be lost if the stream ended
            // then. 4 s covers that worst latency with 1.3 s of margin
            // (3.2 s until 14/12/2026), costing at most 2 s more silence,
            // and only for phrases still unanswered.
            first_audio_wait: Duration::from_secs(4),
            // Only a safeguard (6 s until 14/12/2026): the stream ends
            // once the translation is quiet, never while it is audible,
            // unless it never stops.
            tail_max: Duration::from_secs(20),
            continuous_idle: Duration::from_secs(30),
            continuous_silence_max: CONTINUOUS_SILENCE_MAX,
            idle_close: INACTIVITY_CLOSE,
            idle_stop: Duration::from_secs(10 * 60),
            connect_timeout: Duration::from_secs(10),
            connect_silence: Duration::from_secs(3),
            backoff: Backoff::default(),
            renew_at_age: Duration::from_secs(55 * 60),
            assumed_lifetime: Duration::from_secs(58 * 60),
            switch_pause: Duration::from_millis(300),
            switch_margin: Duration::from_secs(10),
            // 300 ms until 14/12/2026: the replaced session's last
            // sentence was cut in its own pauses.
            drain_quiet: Duration::from_secs(2),
            // 2 s until 14/12/2026 even with the replacement's sound
            // waiting: every switch left a 2 s gap.
            drain_successor_quiet: Duration::from_millis(1_500),
            drain_wait: Duration::from_secs(3),
            drain_max: Duration::from_secs(10),
            drain_deadline_margin: Duration::from_secs(2),
            pending_output_max: Duration::from_secs(30),
            audible_floor: 32,
            config_debounce: Duration::from_millis(400),
            close_timeout: Duration::from_secs(5),
            flush_max: Duration::from_secs(3),
            quota_retry: Duration::from_secs(60),
            connection: ConnectionThresholds::default(),
            recording_max: crate::pipeline::recording::MAX_RECORDING,
            burst_factor: crate::pipeline::uplink::DEFAULT_BURST_FACTOR,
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
        assert!(policy.tail_quiet <= policy.speech_tail);
        assert!(policy.tail_max > Duration::from_millis(2_700) + policy.tail_quiet);
        assert!(policy.tail_max <= Duration::from_secs(20));
        assert!(policy.continuous_idle > policy.tail_max);
    }

    #[test]
    fn first_audio_wait_covers_the_measured_latency_within_the_limit() {
        let policy = Policy::default();
        assert!(policy.first_audio_wait > Duration::from_millis(2_700));
        assert!(policy.first_audio_wait > policy.speech_tail);
        assert!(policy.first_audio_wait <= policy.tail_max);
    }

    #[test]
    fn a_replaced_session_drains_as_long_as_a_tail_waits_for_quiet() {
        let policy = Policy::default();
        assert_eq!(policy.drain_quiet, policy.tail_quiet);
        assert!(policy.drain_wait.max(policy.drain_quiet) < policy.drain_max);
    }

    #[test]
    fn a_replaced_session_with_its_successor_heard_outlasts_a_pause() {
        let policy = Policy::default();
        assert!(policy.drain_successor_quiet < policy.drain_quiet);
        // Pauses of the model inside a translation exceed 750 ms; a gap is
        // better than a cut, but it stays under the drain's own quiet.
        assert!(policy.drain_successor_quiet >= Duration::from_millis(1_000));
        assert!(policy.drain_successor_quiet <= Duration::from_millis(1_500));
        assert!(policy.drain_deadline_margin < policy.switch_margin);
    }

    #[test]
    fn a_continuous_stream_without_sound_ends_after_the_ceiling() {
        let policy = Policy::default();
        assert_eq!(policy.continuous_silence_max, CONTINUOUS_SILENCE_MAX);
        assert!(policy.continuous_silence_max > policy.continuous_idle);
    }

    #[test]
    fn idle_closure_stays_under_the_documented_inactivity_limit() {
        let policy = Policy::default();
        assert!(policy.idle_close < Duration::from_secs(120));
        assert_eq!(policy.idle_close, INACTIVITY_CLOSE);
    }

    #[test]
    fn translation_stops_by_itself_long_after_the_session_closed() {
        let policy = Policy::default();
        assert!(policy.idle_stop > policy.continuous_silence_max + policy.idle_close);
    }

    #[test]
    fn a_closing_session_is_forgotten_before_a_connection_times_out() {
        let policy = Policy::default();
        assert!(policy.close_timeout < policy.connect_timeout);
        assert!(policy.config_debounce >= Duration::from_millis(300));
        assert!(policy.config_debounce <= Duration::from_millis(500));
    }
}
