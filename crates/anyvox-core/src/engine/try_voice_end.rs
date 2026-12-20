//! End of "try my voice": the user finishes their recording, its translation
//! plays, then the engine goes back to the call mode by itself, so that the
//! microphone never stays open behind a finished try.

use crate::config::mode::Mode;
use crate::engine::engine::Engine;

impl Engine {
    /// Finishes the recording ([`EngineCommand::FinishTryVoice`](crate::api::command::EngineCommand::FinishTryVoice)).
    pub(super) fn finish_try_voice(&mut self) {
        let now = self.deps.clock.now();
        self.outbound.finish_sentence(now);
        self.leave_finished_try();
    }

    /// Back to the call mode once the try is over, keeping how it ended. A
    /// blocked session keeps the mode: its cause is what the user must read.
    pub(super) fn leave_finished_try(&mut self) {
        let Some(outcome) = self.outbound.sentence_outcome() else {
            return;
        };
        let blocked = self
            .outbound
            .supervisor_mut()
            .is_some_and(|supervisor| supervisor.block_cause().is_some());
        if blocked {
            return;
        }
        self.set_mode(Mode::Call);
        self.try_voice_outcome = outcome;
    }
}
