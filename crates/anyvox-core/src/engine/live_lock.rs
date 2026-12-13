//! Settings locked while their mode translates (`locked_while_live`): the
//! application of the call or the "listen" mode. Changing them would swap
//! what is translated in the middle of it; the user stops first. A refused
//! change is reported as [`ErrorCode::LockedWhileLive`] and leaves the
//! setting as it was. Setting the same value again is never refused.

use crate::config::mode::Mode;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;

impl Engine {
    /// Whether a setting of `mode` may change now; reports the refusal
    /// otherwise. `same`: the new value is the current one.
    pub(super) fn unlocked(&mut self, mode: Mode, same: bool) -> bool {
        if same || !self.is_live_in(mode) {
            return true;
        }
        self.report(ErrorCode::LockedWhileLive);
        false
    }

    /// Whether `mode` is the current one and translating.
    pub(super) fn is_live_in(&self, mode: Mode) -> bool {
        self.snapshot.mode == mode && self.toggle.is_on()
    }
}
