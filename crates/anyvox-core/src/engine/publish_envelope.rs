//! Sound traces handed out by the [`Engine`]: every 50 ms, the windows each
//! direction changed (see `metrics/envelope_trace.rs`), while the level
//! meters are subscribed and the direction hears or plays something.
//! Otherwise the windows changed are dropped: an idle direction sends no
//! stream of empty windows, and a new subscriber starts from the present.

use std::time::Duration;

use crate::api::event::EngineEvent;
use crate::engine::engine::Engine;
use crate::ports::clock::Timestamp;

/// Shortest time between two rounds of sound trace events (20 Hz at most).
pub(super) const ENVELOPE_INTERVAL: Duration = Duration::from_millis(50);

impl Engine {
    pub(super) fn publish_envelope(&mut self, now: Timestamp) {
        let due = self
            .last_envelope
            .is_none_or(|at| now.saturating_duration_since(at) >= ENVELOPE_INTERVAL);
        if !due {
            return;
        }
        self.last_envelope = Some(now);
        for direction in [&mut self.outbound, &mut self.inbound] {
            if !(self.levels_subscribed && direction.any_stream_open()) {
                // Nobody to tell: dropped without building a batch.
                direction.clear_envelope();
                continue;
            }
            if let Some(batch) = direction.take_envelope() {
                self.events.push_back(EngineEvent::Envelope {
                    direction: direction.direction(),
                    batch,
                });
            }
        }
    }
}
