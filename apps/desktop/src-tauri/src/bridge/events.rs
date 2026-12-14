//! The bridge loop: engine events in, interface events out.

use std::sync::mpsc::Receiver;
use std::time::Instant;

use anyvox_core::api::event::EngineEvent;

use crate::bridge::UiSink;
use crate::bridge::journal;
use crate::bridge::levels::{LevelSubscriptions, LevelThrottle};
use crate::dto::envelope::DirectionEnvelopeDto;
use crate::dto::event::EventDto;

/// Forwards every event until the engine stops (the channel closes).
pub fn pump(events: &Receiver<EngineEvent>, sink: &dyn UiSink, levels: &LevelSubscriptions) {
    let mut throttle = LevelThrottle::default();
    for event in events {
        match event {
            EngineEvent::Levels(frame) => {
                if levels.is_active() && throttle.allow(Instant::now()) {
                    sink.levels(&frame.into());
                }
            }
            EngineEvent::Envelope { direction, batch } => {
                // Not throttled: each batch carries windows the next one
                // may not repeat.
                if levels.is_active() {
                    sink.envelope(&DirectionEnvelopeDto::new(direction, batch));
                }
            }
            other => {
                journal::record(&other);
                if let Some(dto) = EventDto::from_engine(&other) {
                    sink.event(&dto);
                }
            }
        }
    }
    log::info!("engine events closed, bridge stopped");
}
