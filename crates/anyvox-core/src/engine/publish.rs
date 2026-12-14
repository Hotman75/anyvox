//! What the [`Engine`] publishes after each command and tick: each direction's
//! snapshot (the counters alone, sending and dropped translation, at most
//! once a second), usage (at most once a second while audio is sent), the
//! elapsed translation time and the level meters (30 Hz at most, when
//! subscribed), the sound traces (`publish_envelope.rs`), and the "try my
//! voice" state when it changes. At shutdown,
//! counters and usage go out without waiting.

use std::time::Duration;

use crate::api::event::EngineEvent;
use crate::api::levels::LevelsFrame;
use crate::engine::engine::Engine;
use crate::ports::clock::Timestamp;

/// Shortest time between two level events (30 Hz at most).
const LEVELS_INTERVAL: Duration = Duration::from_millis(33);

/// Shortest time between two usage events caused by audio sent.
const USAGE_INTERVAL: Duration = Duration::from_secs(1);

/// Shortest time between two snapshots published for the sending counters
/// alone (refusals and dropped chunks may change on every block).
const COUNTERS_INTERVAL: Duration = Duration::from_secs(1);

impl Engine {
    /// Copies what changed into the snapshot and emits periodic events.
    pub(super) fn publish(&mut self, now: Timestamp) {
        self.publish_elapsed(now);
        let mut changed = false;
        for direction in [&mut self.outbound, &mut self.inbound] {
            let state = direction.state_mut();
            self.counters_pending |= state.take_counters_changed();
            self.usage_pending |= state.take_usage_changed();
            changed |= state.take_changed();
        }
        let counters_due = self
            .last_counters
            .is_none_or(|at| now.saturating_duration_since(at) >= COUNTERS_INTERVAL);
        if changed || (self.counters_pending && counters_due) {
            // Any copy carries the counters too.
            self.snapshot.outbound = self.outbound.state().snapshot().clone();
            self.snapshot.inbound = self.inbound.state().snapshot().clone();
            self.changed = true;
            if self.counters_pending {
                self.counters_pending = false;
                self.last_counters = Some(now);
            }
        }
        let usage_due = self
            .last_usage
            .is_none_or(|at| now.saturating_duration_since(at) >= USAGE_INTERVAL);
        if self.usage_pending && usage_due {
            self.usage_pending = false;
            self.last_usage = Some(now);
            self.snapshot.usage.session = self
                .outbound
                .state()
                .usage()
                .saturating_add(self.inbound.state().usage());
            self.changed = true;
            self.events
                .push_back(EngineEvent::UsageChanged(self.snapshot.usage));
        }
        self.publish_try_voice();
        self.publish_recording();
        self.publish_levels(now);
        self.publish_envelope(now);
    }

    fn publish_try_voice(&mut self) {
        let try_voice = self.outbound.try_voice();
        if try_voice == self.snapshot.sentence {
            return;
        }
        self.snapshot.sentence = try_voice;
        self.changed = true;
        self.events
            .push_back(EngineEvent::TryVoiceChanged(try_voice));
    }

    fn publish_elapsed(&mut self, now: Timestamp) {
        let elapsed = Duration::from_secs(self.toggle.elapsed(now).as_secs());
        if elapsed == self.snapshot.translation_elapsed {
            return;
        }
        self.snapshot.translation_elapsed = elapsed;
        self.changed = true;
        if self.toggle.is_on() {
            self.events
                .push_back(EngineEvent::TranslationElapsed(elapsed));
        }
    }

    fn publish_levels(&mut self, now: Timestamp) {
        let due = self
            .last_levels
            .is_none_or(|at| now.saturating_duration_since(at) >= LEVELS_INTERVAL);
        if !due {
            return;
        }
        self.last_levels = Some(now);
        let outbound = self.outbound.state_mut().take_peaks();
        let inbound = self.inbound.state_mut().take_peaks();
        if self.levels_subscribed {
            self.events
                .push_back(EngineEvent::Levels(LevelsFrame { outbound, inbound }));
        }
    }
}
