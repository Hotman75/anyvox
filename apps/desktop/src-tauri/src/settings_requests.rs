//! The settings asked for from outside their page: the section waiting to be
//! shown by the main window, which may still be loading.

use std::sync::{Mutex, PoisonError};

/// Section waiting to be shown, if any: the last one asked for wins.
#[derive(Debug, Default)]
pub struct SettingsRequests {
    waiting: Mutex<Option<String>>,
}

impl SettingsRequests {
    /// Records a request for `section`.
    pub fn ask(&self, section: &str) {
        *self.waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some(section.to_owned());
    }

    /// The section waiting, forgotten once taken.
    pub fn take(&self) -> Option<String> {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_section_asked_for_is_taken_once() {
        let requests = SettingsRequests::default();
        assert_eq!(requests.take(), None);
        requests.ask("voice");
        requests.ask("usage");
        assert_eq!(requests.take().as_deref(), Some("usage"));
        assert_eq!(requests.take(), None);
    }
}
