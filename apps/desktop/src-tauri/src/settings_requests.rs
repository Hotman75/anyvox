//! Requests to open the settings window: the last section asked for, and
//! one opening at a time.
//!
//! Two separate locks: opening the window waits for the main thread, where
//! the command reading the section runs, so the section is never locked
//! meanwhile.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::settings_window::SECTIONS;

/// Last section requested, and the turn of the request opening the window.
#[derive(Debug)]
pub struct SettingsRequests {
    /// Locked only to read or write it.
    section: Mutex<String>,
    /// Held while a request opens the window.
    opening: Mutex<()>,
}

impl Default for SettingsRequests {
    fn default() -> Self {
        Self {
            section: Mutex::new(SECTIONS[0].to_owned()),
            opening: Mutex::default(),
        }
    }
}

impl SettingsRequests {
    /// The last section requested. Never waits for a window being opened.
    pub fn current(&self) -> String {
        self.section
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Records a request for `section`.
    pub fn ask(&self, section: &str) {
        let mut current = self.section.lock().unwrap_or_else(PoisonError::into_inner);
        section.clone_into(&mut current);
    }

    /// Waits for the request opening the window, if any, then holds the
    /// next ones back until dropped. Never from the main thread, which the
    /// holder waits for.
    pub fn take_turn(&self) -> MutexGuard<'_, ()> {
        self.opening.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

    #[test]
    fn requests_start_on_the_first_section() {
        assert_eq!(SettingsRequests::default().current(), SECTIONS[0]);
    }

    #[test]
    fn the_section_is_read_and_asked_while_the_window_opens() {
        let requests = Arc::new(SettingsRequests::default());
        let turn = requests.take_turn();
        let (send, answer) = channel();
        std::thread::spawn({
            let requests = Arc::clone(&requests);
            move || {
                requests.ask("usage");
                let _ = send.send(requests.current());
            }
        });
        let read = answer.recv_timeout(Duration::from_secs(5));
        assert_eq!(read.as_deref(), Ok("usage"));
        drop(turn);
    }
}
