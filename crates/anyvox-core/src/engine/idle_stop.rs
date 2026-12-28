//! Automatic stop: translation left on while nothing is heard for
//! [`Policy::idle_stop`](crate::session::policy::Policy::idle_stop) (a call
//! ended, an application paused) is switched off as the user would, with
//! [`ErrorCode::IdleStopped`] to say why. A recording in memory is kept, as
//! on any stop. The "try my voice" mode, which the switch does not drive,
//! is left alone, and so is a pause, chosen by the user: its quiet does not
//! count, the wait starting over once resumed.

use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::ports::clock::Timestamp;

impl Engine {
    /// Switches translation off once no active direction has heard speech
    /// nor the user received a translation, played or written, for long
    /// enough.
    pub(super) fn check_idle_stop(&mut self, now: Timestamp) {
        // Taken on every tick: only words received since the last one count.
        let words = self.inbound.state_mut().take_words_received();
        if !self.toggle.is_on() || self.is_paused() || words || self.hears_something() {
            self.quiet_since = None;
            return;
        }
        let since = *self.quiet_since.get_or_insert(now);
        if now.saturating_duration_since(since) < self.policy.idle_stop {
            return;
        }
        // The reason first: the interface has it when the switch goes off.
        self.report(ErrorCode::IdleStopped);
        self.switch_translation(false);
        self.quiet_since = None;
    }

    /// Whether an active direction hears speech, or the inbound one plays
    /// its translation (quiet speech, sent continuously, may be translated
    /// without being detected).
    fn hears_something(&self) -> bool {
        let speech = [&self.outbound, &self.inbound]
            .into_iter()
            .any(|direction| direction.is_active() && direction.hears_speech());
        speech || (self.inbound.is_active() && self.inbound.played().audible_within(1))
    }
}
