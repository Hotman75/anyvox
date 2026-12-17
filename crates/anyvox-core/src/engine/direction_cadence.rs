//! Block cadence of the outbound direction: microphone blocks as they
//! arrive, dated from their capture, at most [`MAX_BLOCKS_PER_RUN`] per run.
//!
//! When the microphone is missing, failed or reattaching, or running but
//! delivering nothing for 20 ms, blocks of silence keep the cadence on the
//! clock so sessions, timers and the cable go on. A running microphone
//! that is only late will deliver the missing blocks: its silence feeds the
//! cable and the timers but is not analysed (held audio still goes out), and
//! its late blocks, once they come, go to the uplink only, since silence
//! already filled their time on the cable. The service so receives the
//! microphone's audio exactly, with no hole nor added time, and the cable
//! stays in real time. A microphone gone (missing, failed, reattaching), or
//! silent for over [`GAP_LIMIT`] while running, is not counted on any more:
//! its silence goes through the whole chain, so speech ends and the stream
//! is ended, without the detector learning anything from it.
//!
//! Each block read is first brought back to its own level if the listened
//! application is lowered (compensated gain, "listen" mode), then screened
//! for echo (`direction_echo.rs`), and
//! after each run the connection quality is judged from the playback
//! backlog, the send queue and the holes of the output.

use std::time::Duration;

use crate::audio::block::AudioBlock;
use crate::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, duration_of};
use crate::echo::envelope::EchoEnvelope;
use crate::engine::direction::{Events, OutboundDirection, before};
use crate::ports::clock::Timestamp;
use crate::ports::stream_health::StreamState;
use crate::separation::line::HeardBlock;
use crate::session::action::SendRoute;

/// Most blocks processed in one run, so a stalled thread catches up without
/// starving commands.
const MAX_BLOCKS_PER_RUN: u32 = 20;

/// Blocks a running microphone may fall behind before silence stands in
/// for it (20 ms, under the 30 ms the cable is kept filled to).
const STALL_BLOCKS: u32 = 2;

/// How long a running microphone may stay silent while its silence is kept
/// out of the uplink: beyond, it is a dropout, not jitter, and the silence
/// is treated as heard.
const GAP_LIMIT: Duration = Duration::from_millis(500);

impl OutboundDirection {
    /// Processes the blocks due at `now`, screening what is heard against
    /// what the other direction played (`other_played`).
    /// The streams must have been checked first ([`Self::check_streams`]).
    pub fn run(&mut self, now: Timestamp, other_played: &EchoEnvelope, events: &mut Events) {
        let live = self.source.stream().is_some_and(|source| {
            matches!(
                source.health().state,
                StreamState::Running | StreamState::Starting
            )
        });
        let mut processed = 0;
        if live {
            processed = self.read_source(now, other_played, events);
        } else {
            self.gap_since = None;
        }
        if processed > 0 {
            self.cursor = Some(now);
            self.gap_since = None;
        } else {
            // No microphone, or one running without delivering: silence keeps
            // the cadence. A running microphone gets a little slack for its
            // own jitter, well under what the cable holds, and its silence
            // stays out of the uplink while its blocks may still come.
            let late = live && self.within_gap_limit(now);
            let slack = if late { STALL_BLOCKS } else { 1 };
            processed = self.fill_silence(now, slack, !late, events);
        }
        if processed == 0 {
            self.settle(events);
        }
        self.judge_connection(now, events);
        if let Some(second) = self.second.as_deref_mut() {
            if processed == 0 {
                second.direction.settle(&mut second.events);
            }
            second.direction.judge_connection(now, &mut second.events);
            second.events.clear();
        }
    }

    /// Publishes the playback's figures and judges the connection after a
    /// run.
    fn judge_connection(&mut self, now: Timestamp, events: &mut Events) {
        let backlog = self.outbound.downlink().playback().backlog();
        self.state.set_backlog(backlog);
        let ends = self
            .supervisor
            .as_ref()
            .map(|supervisor| supervisor.stream_end_stats())
            .unwrap_or_default();
        let stats = self.outbound.downlink().playback().stats();
        self.state.set_playback_stats(stats.with_stream_ends(&ends));
        // Audio held while a session opens, then flushed, piles up by
        // design: only a queue growing while sending live counts.
        let live = self.supervisor.as_ref().is_some_and(|supervisor| {
            matches!(supervisor.route(), SendRoute::Send(_)) && !supervisor.awaits_held_audio()
        });
        let queued = if live {
            self.outbound.uplink().queued_chunks()
        } else {
            0
        };
        let dropped = self.outbound.uplink().dropped_chunks();
        let stalled_samples = self
            .active
            .then(|| self.sink.stream().map(|s| s.health().glitched_samples))
            .flatten();
        let connection = self.state.connection_mut();
        connection.on_backlog(backlog, now);
        connection.on_sending(queued, dropped, now);
        if let Some(total) = stalled_samples {
            connection.on_stalls(total, now);
        }
        self.state.update_connection(now, events);
        self.state.update_untranslated(events);
    }

    /// Whether a running microphone delivering nothing at `now` has been
    /// silent for less than [`GAP_LIMIT`] (counted on the clock, however
    /// many blocks of silence a run could make up for).
    fn within_gap_limit(&mut self, now: Timestamp) -> bool {
        let covered = self.cursor.unwrap_or(now);
        let since = *self.gap_since.get_or_insert(covered);
        now.saturating_duration_since(since) < GAP_LIMIT
    }

    /// Processes the microphone blocks available; returns how many.
    fn read_source(
        &mut self,
        now: Timestamp,
        other_played: &EchoEnvelope,
        events: &mut Events,
    ) -> u32 {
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
            self.compensation.apply(start, block.samples_mut());
            self.screen_echo(&mut block, other_played);
            let caught_up = self.stood_in_for(start);
            if !caught_up {
                self.stood_in_until = None;
            }
            let heard = HeardBlock {
                start,
                missing: false,
                block,
            };
            self.hear(now, heard, caught_up, events);
            processed += 1;
        }
        processed
    }

    /// Whether silence already filled, on the cable, the time of the block
    /// captured from `start` (most of it, so timing jitter does not count).
    fn stood_in_for(&self, start: Timestamp) -> bool {
        self.stood_in_until
            .is_some_and(|until| start + BLOCK_DURATION / 2 < until)
    }

    /// Processes blocks of silence for the time elapsed since the cursor,
    /// once at least `slack` blocks are due, through the uplink too if
    /// `to_uplink`; returns how many.
    fn fill_silence(
        &mut self,
        now: Timestamp,
        slack: u32,
        to_uplink: bool,
        events: &mut Events,
    ) -> u32 {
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
        self.stood_in_until = Some(*cursor);
        let count = count.min(MAX_BLOCKS_PER_RUN);
        for index in 0..count {
            let start = before(now, BLOCK_DURATION * (count - index));
            if to_uplink {
                let heard = HeardBlock {
                    start,
                    missing: true,
                    block: AudioBlock::silence(),
                };
                self.hear(now, heard, false, events);
            } else {
                self.pass_gap(now, start, events);
            }
        }
        count
    }
}
