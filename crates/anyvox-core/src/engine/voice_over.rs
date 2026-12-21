//! Voice-over: when the listening chain asks for it (the "listen" mode,
//! and the call mode under hypothesis H38),
//! its application is lowered while its translation plays in the
//! headphones (the inbound direction played an audible block), and the
//! inbound capture is multiplied back by the inverse of the factor in
//! effect (hypothesis H31, not validated: the capture is assumed to follow
//! the application's volume). The application is always set back: when
//! the voice-over stops (switch, mode or application change, quitting, the
//! engine dropped without quitting, a panic of its thread included) and,
//! after a crash, from the journal at the next start.

use crate::config::original_volume::original_depth;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::ports::clock::Timestamp;

impl Engine {
    /// Whether an application is translated with voice-over now (not
    /// while translation is paused: the application is heard at its own
    /// level).
    pub(super) fn is_listening(&self) -> bool {
        self.assembly().voice_over() && self.inbound.is_active() && !self.is_paused()
    }

    /// Lowers, holds or raises the listened application after the inbound
    /// blocks of this tick, and records the factor for the compensated
    /// gain.
    pub(super) fn update_listen_lowering(&mut self, now: Timestamp) {
        if !self.is_listening() {
            return;
        }
        let Some(app) = self
            .assembly()
            .listen
            .as_ref()
            .and_then(|listen| listen.app.clone())
        else {
            return;
        };
        let audible = self.inbound.played().audible_within(1);
        let step = self.lowering.update(
            now,
            &app,
            audible,
            self.deps.app_volume.as_ref(),
            self.deps.volume_restore.as_ref(),
        );
        if step.restored {
            self.inbound.clear_compensation();
        }
        if let Some(factor) = step.factor {
            self.inbound.compensate(now, factor);
        }
        self.report_listen_error(step.error);
    }

    /// Sets the listened application back to its own level at once.
    pub(super) fn restore_listen_volume(&mut self) {
        let error = self.lowering.restore(
            self.deps.app_volume.as_ref(),
            self.deps.volume_restore.as_ref(),
        );
        self.inbound.clear_compensation();
        self.report_listen_error(error);
    }

    /// Applies a new "volume of the original".
    pub(super) fn apply_original_volume(&mut self) {
        self.lowering
            .set_depth(original_depth(self.snapshot.settings.original_volume));
    }

    /// At start: sets back the levels a crash left lowered.
    pub(super) fn recover_app_volume(&mut self) {
        let error = self.lowering.recover(
            self.deps.app_volume.as_ref(),
            self.deps.volume_restore.as_ref(),
        );
        self.report_listen_error(error);
    }

    /// Whether levels wait in the journal for an application not lowered
    /// now (closed when it was to be restored), even while another one is
    /// listened to, or the journal waits to be saved again: the periodic
    /// scan retries them, an audio session coming back raising no device
    /// event.
    pub(super) fn volumes_pending(&self) -> bool {
        self.lowering.has_pending()
    }

    /// Sets back the levels still in the journal (applications that had no
    /// audio session when they were to be restored).
    pub(super) fn restore_pending_volumes(&mut self) {
        if !self.lowering.has_pending() {
            return;
        }
        let error = self.lowering.restore_pending(
            self.deps.app_volume.as_ref(),
            self.deps.volume_restore.as_ref(),
        );
        self.report_listen_error(error);
    }

    fn report_listen_error(&mut self, error: Option<ErrorCode>) {
        if let Some(code) = error {
            self.report(code);
        }
    }
}

/// An engine dropped without quitting (its thread panicked, or the owner
/// let it go) sets the listened application back to its own level. A panic
/// while restoring is swallowed: the journal still holds the level for the
/// next start.
impl Drop for Engine {
    fn drop(&mut self) {
        if self.shut_down || !self.lowering.is_lowered() {
            return;
        }
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.lowering.restore(
                self.deps.app_volume.as_ref(),
                self.deps.volume_restore.as_ref(),
            )
        }));
    }
}
