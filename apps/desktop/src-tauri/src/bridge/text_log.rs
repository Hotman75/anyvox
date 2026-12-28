//! The on-screen text of the current translation, in memory only: a main
//! window opened again shows it from the start. Never written anywhere,
//! emptied when translation starts again and gone when Anyvox quits.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use anyvox_core::config::direction::Direction;
use anyvox_core::ports::clock::Timestamp;
use anyvox_core::text::fragment::TextFragment;
use anyvox_core::text::transcript::Transcript;

use crate::dto::text_line::TextLineDto;

/// The lines so far, shared by the bridge and the windows.
#[derive(Debug)]
pub struct TextLog {
    transcript: Mutex<Transcript>,
    started: Instant,
}

impl Default for TextLog {
    fn default() -> Self {
        Self {
            transcript: Mutex::default(),
            started: Instant::now(),
        }
    }
}

impl TextLog {
    fn transcript(&self) -> MutexGuard<'_, Transcript> {
        self.transcript
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds a piece of text said now; the line it changed, if it shows.
    pub fn push(&self, direction: Direction, fragment: &TextFragment) -> Option<TextLineDto> {
        let now = Timestamp::from_origin(self.started.elapsed());
        self.transcript()
            .push(direction, fragment, now)
            .map(TextLineDto::from)
    }

    /// Every line kept, oldest first.
    pub fn lines(&self) -> Vec<TextLineDto> {
        self.transcript().lines().map(TextLineDto::from).collect()
    }

    /// Forgets every line.
    pub fn clear(&self) {
        self.transcript().clear();
    }
}
