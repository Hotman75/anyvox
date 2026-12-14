//! Bridge from the engine to the interface, independent of Tauri.
//!
//! A thread reads the engine's events for the whole life of the engine,
//! whether a window exists or not, and hands them to a [`UiSink`] (the Tauri
//! window in the app, a recorder in tests). Level frames are forwarded only
//! while a window is subscribed, at 30 Hz at most; sound trace batches only
//! while a window is subscribed too (the engine makes them at 20 Hz). The
//! thread ends when the engine stops.

pub mod events;
pub mod journal;
pub mod levels;

use std::io;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::{self, JoinHandle};

use anyvox_core::api::event::EngineEvent;

use crate::bridge::levels::LevelSubscriptions;
use crate::dto::envelope::DirectionEnvelopeDto;
use crate::dto::event::EventDto;
use crate::dto::levels::LevelsDto;

/// Name of the interface event carrying an [`EventDto`].
pub const EVENT_CHANNEL: &str = "engine:event";

/// Name of the interface event carrying a [`LevelsDto`].
pub const LEVELS_CHANNEL: &str = "engine:levels";

/// Name of the interface event carrying a [`DirectionEnvelopeDto`].
pub const ENVELOPE_CHANNEL: &str = "engine:envelope";

/// Where the bridge delivers what the interface must see.
pub trait UiSink: Send + Sync {
    /// Delivers an engine event.
    fn event(&self, event: &EventDto);
    /// Delivers a level frame.
    fn levels(&self, levels: &LevelsDto);
    /// Delivers a sound trace batch.
    fn envelope(&self, envelope: &DirectionEnvelopeDto);
}

/// Starts the bridge thread.
pub fn spawn(
    events: Receiver<EngineEvent>,
    sink: Arc<dyn UiSink>,
    levels: Arc<LevelSubscriptions>,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("anyvox-bridge".to_owned())
        .spawn(move || events::pump(&events, sink.as_ref(), &levels))
}
