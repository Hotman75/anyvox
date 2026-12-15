//! Playback summary of a translation, handed out when it is switched off:
//! how often and how long the translation ran dry while being played, how
//! long the output starved because the computer was late, and how far behind
//! the playback fell.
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
        self.outbound.state_mut().restart_longest_backlog();
        self.inbound.state_mut().restart_longest_backlog();
    }

    /// Translation is being switched off: one summary per direction that
    /// was translating.
    pub(super) fn emit_playback_summary(&mut self) {
        let counters = self.playback_counters();
        let late = [&self.outbound, &self.inbound].map(|d| {
            let state = d.state();
            [state.stalled(), state.longest_backlog()]
                .map(|time| u64::try_from(time.as_millis()).unwrap_or(u64::MAX))
        });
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
                    stall_ms: late[index][0],
                    max_backlog_ms: late[index][1],
                });
            }
        }
    }
}
