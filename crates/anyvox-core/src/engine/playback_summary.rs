//! Playback summary of a translation, handed out when it is switched off:
//! how often and how long the translation ran dry while being played.
//! Counts and durations only.

use crate::api::event::EngineEvent;
use crate::audio::playback_stats::PlaybackStats;
use crate::config::direction::Direction;
use crate::engine::engine::Engine;

impl Engine {
    /// Counters of both directions now (outbound, inbound).
    fn playback_counters(&self) -> [PlaybackStats; 2] {
        [&self.outbound, &self.inbound].map(|d| d.state().snapshot().playback)
    }

    /// Translation is being switched on: the summary starts here.
    pub(super) fn start_playback_summary(&mut self) {
        self.playback_at_start = self.playback_counters();
    }

    /// Translation is being switched off: one summary per direction that
    /// was translating.
    pub(super) fn emit_playback_summary(&mut self) {
        let counters = self.playback_counters();
        let active = [self.outbound.is_active(), self.inbound.is_active()];
        for (index, direction) in [Direction::Outbound, Direction::Inbound]
            .into_iter()
            .enumerate()
        {
            if active[index] {
                let start = self.playback_at_start[index];
                self.events.push_back(EngineEvent::PlaybackSummary {
                    direction,
                    gaps: counters[index].gaps.saturating_sub(start.gaps),
                    gap_ms: counters[index].gap_ms.saturating_sub(start.gap_ms),
                });
            }
        }
    }
}
