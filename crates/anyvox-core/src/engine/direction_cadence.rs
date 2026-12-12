//! Block cadence of the outbound direction: microphone blocks as they
//! arrive, dated from their capture, at most [`MAX_BLOCKS_PER_RUN`] per run.
//!
//! When the microphone is missing, failed or reattaching, or running but
//! delivering nothing for 20 ms, blocks of silence keep the cadence on the
//! clock so sessions, timers and the cable go on.

use crate::audio::block::AudioBlock;
use crate::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, duration_of};
use crate::engine::direction::{Events, OutboundDirection, before};
use crate::ports::clock::Timestamp;
use crate::ports::stream_health::StreamState;

/// Most blocks processed in one run, so a stalled thread catches up without
/// starving commands.
const MAX_BLOCKS_PER_RUN: u32 = 20;

/// Blocks a running microphone may fall behind before silence stands in
/// for it (20 ms, under the 30 ms the cable is kept filled to).
const STALL_BLOCKS: u32 = 2;

impl OutboundDirection {
    /// Processes the blocks due at `now`.
    pub fn run(&mut self, now: Timestamp, events: &mut Events) {
        self.check_streams(events);

        let live = self.source.stream().is_some_and(|source| {
            matches!(
                source.health().state,
                StreamState::Running | StreamState::Starting
            )
        });
        let mut processed = 0;
        if live {
            processed = self.read_source(now, events);
        }
        if processed > 0 {
            self.cursor = Some(now);
        } else {
            // No microphone, or one running without delivering: silence keeps
            // the cadence. A running microphone gets a little slack for its
            // own jitter, well under what the cable holds.
            let slack = if live { STALL_BLOCKS } else { 1 };
            processed = self.fill_silence(now, slack, events);
        }
        if processed == 0 {
            self.settle(events);
        }
        self.state
            .set_backlog(self.outbound.downlink().playback().backlog());
    }

    /// Processes the microphone blocks available; returns how many.
    fn read_source(&mut self, now: Timestamp, events: &mut Events) -> u32 {
        let mut block = AudioBlock::silence();
        let mut processed = 0;
        while processed < MAX_BLOCKS_PER_RUN {
            let Some(source) = self.source.stream() else {
                break;
            };
            if source.available() < BLOCK_SAMPLES {
                break;
            }
            source.read(block.samples_mut());
            let behind = duration_of(INTERNAL_SAMPLE_RATE, source.available());
            let start = before(now, behind + BLOCK_DURATION);
            self.process_block(now, start, &block, events);
            processed += 1;
        }
        processed
    }

    /// Processes blocks of silence for the time elapsed since the cursor,
    /// once at least `slack` blocks are due; returns how many.
    fn fill_silence(&mut self, now: Timestamp, slack: u32, events: &mut Events) -> u32 {
        let cursor = self.cursor.get_or_insert(now);
        let due = now.saturating_duration_since(*cursor).as_nanos() / BLOCK_DURATION.as_nanos();
        let count = u32::try_from(due).unwrap_or(u32::MAX);
        if count < slack {
            return 0;
        }
        if count > MAX_BLOCKS_PER_RUN {
            *cursor = now;
        } else {
            *cursor = *cursor + BLOCK_DURATION * count;
        }
        let silence = AudioBlock::silence();
        let count = count.min(MAX_BLOCKS_PER_RUN);
        for index in 0..count {
            let start = before(now, BLOCK_DURATION * (count - index));
            self.process_block(now, start, &silence, events);
        }
        count
    }
}
