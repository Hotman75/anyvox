//! Input tokens over a sliding minute, the measure the free tier is limited
//! by.

use std::collections::VecDeque;
use std::time::Duration;

use crate::ports::clock::Timestamp;

/// Length of the window.
const WINDOW: Duration = Duration::from_secs(60);

/// Tokens counted during the last minute.
#[derive(Clone, Debug, Default)]
pub struct MinuteWindow {
    counts: VecDeque<(Timestamp, u64)>,
    sum: u64,
}

impl MinuteWindow {
    /// Adds `tokens` counted at `now`; returns the total of the last minute.
    pub fn add(&mut self, now: Timestamp, tokens: u64) -> u64 {
        while let Some((at, count)) = self.counts.front().copied() {
            if now.saturating_duration_since(at) < WINDOW {
                break;
            }
            self.counts.pop_front();
            self.sum = self.sum.saturating_sub(count);
        }
        if tokens > 0 {
            self.counts.push_back((now, tokens));
            self.sum = self.sum.saturating_add(tokens);
        }
        self.sum
    }
}
