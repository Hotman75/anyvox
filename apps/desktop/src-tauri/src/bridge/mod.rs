//! Bridge from the engine to the interface, independent of Tauri.
//!
//! A thread reads the engine's events for the whole life of the engine,
//! whether a window exists or not, and hands them to a [`UiSink`] (the Tauri
//! window in the app, a recorder in tests). Level frames are forwarded only
//! while a window is subscribed, at 30 Hz at most; sound trace batches only
//! while a window is subscribed too (the engine makes them at 20 Hz). The
//! translation's words go to the [`TextLog`] and to the windows, never to the
//! journal. The
//! thread ends when the engine stops.

pub mod events;
pub mod journal;
pub mod levels;
pub mod text_log;

use std::io;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::{self, JoinHandle};

use anyvox_core::api::event::EngineEvent;

use crate::bridge::levels::LevelSubscriptions;
use crate::bridge::text_log::TextLog;
use crate::dto::envelope::DirectionEnvelopeDto;
use crate::dto::event::EventDto;
use crate::dto::levels::LevelsDto;
use crate::dto::text_line::TextLineDto;

/// Name of the interface event carrying an [`EventDto`].
pub const EVENT_CHANNEL: &str = "engine:event";

/// Name of the interface event carrying a [`LevelsDto`].
pub const LEVELS_CHANNEL: &str = "engine:levels";

/// Name of the interface event carrying a [`DirectionEnvelopeDto`].
pub const ENVELOPE_CHANNEL: &str = "engine:envelope";

/// Name of the interface event carrying a [`TextLineDto`].
pub const TEXT_CHANNEL: &str = "engine:text";

/// Where the bridge delivers what the interface must see.
pub trait UiSink: Send + Sync {
    /// Delivers an engine event.
    fn event(&self, event: &EventDto);
    /// Delivers a level frame.
    fn levels(&self, levels: &LevelsDto);
    /// Delivers a sound trace batch.
    fn envelope(&self, envelope: &DirectionEnvelopeDto);
    /// Delivers a line of text, new or grown.
    fn text(&self, line: &TextLineDto);
}

/// Starts the bridge thread.
pub fn spawn(
    events: Receiver<EngineEvent>,
    sink: Arc<dyn UiSink>,
    levels: Arc<LevelSubscriptions>,
    text: Arc<TextLog>,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("anyvox-bridge".to_owned())
        .spawn(move || events::pump(&events, sink.as_ref(), &levels, &text))
}
