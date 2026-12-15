//! Name of the translation model, changeable while the client runs.
//!
//! Google renames and retires models; the application may learn the new name
//! (from its published data file) without being updated. Sessions read the
//! cell when they open, and tell it when the service refuses the model, so
//! whoever owns the name can look for a newer one at once.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Debug)]
struct State {
    name: String,
    refused: bool,
}

/// Shared name of the model the next sessions ask for.
#[derive(Clone, Debug)]
pub struct ModelCell(Arc<(Mutex<State>, Condvar)>);

impl ModelCell {
    /// Cell holding `name`, as sent to the service (`models/…`).
    pub fn new(name: impl Into<String>) -> Self {
        let state = State {
            name: name.into(),
            refused: false,
        };
        Self(Arc::new((Mutex::new(state), Condvar::new())))
    }

    /// The name in use.
    pub fn name(&self) -> String {
        self.lock().name.clone()
    }

    /// Uses `name` from the next session on. A refusal of the former name
    /// not read yet is forgotten.
    pub fn set(&self, name: impl Into<String>) {
        let name = name.into();
        let mut state = self.lock();
        if state.name != name {
            state.name = name;
            state.refused = false;
        }
    }

    /// The service refused `name`. Ignored if another name was set since.
    pub(crate) fn report_refused(&self, name: &str) {
        let mut state = self.lock();
        if state.name == name {
            state.refused = true;
            self.0.1.notify_all();
        }
    }

    /// Waits until the model is refused, at most `timeout`. Returns whether
    /// it was, and forgets it.
    pub fn wait_refused(&self, timeout: Duration) -> bool {
        let (mut state, _) = self
            .0
            .1
            .wait_timeout_while(self.lock(), timeout, |state| !state.refused)
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut state.refused)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_told_once() {
        let cell = ModelCell::new("models/a");
        assert!(!cell.wait_refused(Duration::ZERO));
        cell.report_refused("models/a");
        assert!(cell.wait_refused(Duration::from_secs(5)));
        assert!(!cell.wait_refused(Duration::ZERO));
    }

    #[test]
    fn a_refusal_of_a_former_name_is_ignored() {
        let cell = ModelCell::new("models/a");
        let shared = cell.clone();
        shared.set("models/b");
        assert_eq!(cell.name(), "models/b");
        cell.report_refused("models/a");
        assert!(!cell.wait_refused(Duration::ZERO));
        // Refused, then replaced before anyone asked.
        cell.report_refused("models/b");
        cell.set("models/c");
        assert!(!cell.wait_refused(Duration::ZERO));
    }
}
