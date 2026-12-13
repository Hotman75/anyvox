//! Changing which way a call is translated, live or not: only the chain
//! whose presence changes starts or stops (its streams open or close, its
//! session is switched on or off); the other chain, its streams and its
//! session are left untouched, never renewed.

use crate::config::call_scope::CallScope;
use crate::engine::engine::Engine;

impl Engine {
    /// Applies a new call scope.
    pub(super) fn set_call_scope(&mut self, scope: CallScope) {
        let had_voice = self.assembly().voice.is_some();
        if !self.edit_settings(|s| s.call_scope = scope) {
            return;
        }
        if self.assembly().voice.is_some() != had_voice {
            // A voice chain coming back reports its missing cable anew.
            self.outbound.forget_output_error();
        }
        self.refresh_devices();
        self.apply_activity();
    }
}
