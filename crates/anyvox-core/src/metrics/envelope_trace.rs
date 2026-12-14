//! Sound traces of one direction, gathered block by block on the engine
//! thread and handed out as [`EnvelopeBatch`]es (see `api/envelope.rs`).
//!
//! Each 20 ms window keeps the peak of three sounds, taken where they really
//! are:
//!
//! - **captured**: each block heard, before any choice, at its capture time;
//! - **sent**: the audio handed to the session, traced back to the window
//!   it was captured in (held audio goes out later, in a burst: its windows
//!   are sent again, now marked sent). Audio never sent leaves it at zero;
//! - **played**: the translation as played, after the playback buffer's
//!   fades and the gain, at the time of the block it went out with.
//!
//! A hole in the translation (the playback buffer ran dry inside a reply,
//! and the reply came back) is known once playback resumes: the windows it
//! covered are marked then, and sent again.
//!
//! Windows are numbered on the engine clock; blocks are placed end to end
//! ([`BlockClock`]). Only the windows changed since the last batch go out,
//! from the oldest one changed to the newest one changed (a burst marking
//! old windows sent does not send the newer ones again). Storage is
//! allocated once; only the batches allocate, and dropping the changes
//! ([`EnvelopeTrace::clear_changed`]) does not.

use std::fmt;
use std::time::Duration;

use crate::api::envelope::{ENVELOPE_WINDOW, EnvelopeBatch, level_byte};
use crate::audio::playback_stats::PlaybackStats;
use crate::metrics::block_clock::BlockClock;
use crate::ports::clock::Timestamp;

/// Windows kept (10.24 s): past this age a window can no longer change.
const WINDOWS: usize = 512;

/// Blocks whose window is remembered for the audio sent late (10.24 s:
/// more than the audio held while a session opens plus the pre-roll).
const ORDINALS: usize = 1_024;

/// No window, or no block, in this slot.
const EMPTY: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Window {
    seq: u64,
    captured: f32,
    sent: f32,
    played: f32,
    gap: bool,
}

impl Window {
    const fn empty(seq: u64) -> Self {
        Self {
            seq,
            captured: 0.0,
            sent: 0.0,
            played: 0.0,
            gap: false,
        }
    }
}

/// Number of the window holding the instant `at` after the clock's origin.
fn window_of(at: Duration) -> u64 {
    let window = ENVELOPE_WINDOW.as_millis();
    u64::try_from(at.as_millis() / window).unwrap_or(u64::MAX - 1)
}

/// Windows of one direction, from its blocks.
pub struct EnvelopeTrace {
    windows: Box<[Window]>,
    /// Window of each block analysed, by its uplink ordinal.
    ordinals: Box<[(u64, u64)]>,
    capture: BlockClock,
    play: BlockClock,
    newest: Option<u64>,
    /// Oldest and newest windows changed since the last batch.
    changed: Option<(u64, u64)>,
    /// Holes counted, and their total length in ms, when last told.
    holes_seen: Option<(u64, u64)>,
}

impl EnvelopeTrace {
    /// No window yet.
    pub fn new() -> Self {
        Self {
            windows: vec![Window::empty(EMPTY); WINDOWS].into_boxed_slice(),
            ordinals: vec![(EMPTY, 0); ORDINALS].into_boxed_slice(),
            capture: BlockClock::new(),
            play: BlockClock::new(),
            newest: None,
            changed: None,
            holes_seen: None,
        }
    }

    /// A block heard, captured from `at`, with linear peak `peak`;
    /// `ordinal` is its uplink ordinal (see [`EnvelopeTrace::sent`]).
    pub fn captured(&mut self, at: Timestamp, ordinal: u64, peak: f32) {
        let seq = window_of(self.capture.place(at));
        self.ordinals[slot(ordinal, ORDINALS)] = (ordinal, seq);
        self.touch(seq, |w| w.captured = w.captured.max(peak));
    }

    /// Audio of the block of uplink `ordinal` was sent, with linear peak
    /// `peak`: its window is marked sent. Ignored for a block too old to
    /// be remembered.
    pub fn sent(&mut self, ordinal: u64, peak: f32) {
        let (stored, seq) = self.ordinals[slot(ordinal, ORDINALS)];
        if stored == ordinal {
            self.touch(seq, |w| w.sent = w.sent.max(peak));
        }
    }

    /// A block went out for the time from `at`, the translation in it
    /// played with linear peak `peak`.
    pub fn played(&mut self, at: Timestamp, peak: f32) {
        let seq = window_of(self.play.place(at));
        self.touch(seq, |w| w.played = w.played.max(peak));
    }

    /// The playback buffer's hole counts after the last block played: a
    /// new hole ended there, its windows (before that block) are marked.
    /// Counts going back (another buffer) are taken as the new reference.
    pub fn playback(&mut self, stats: PlaybackStats) {
        let now = (stats.gaps, stats.gap_ms);
        let before = self.holes_seen.replace(now);
        let Some((gaps, gap_ms)) = before else {
            return;
        };
        if stats.gaps <= gaps || stats.gap_ms < gap_ms {
            return;
        }
        let Some(end) = self.play.last() else {
            return;
        };
        let length = Duration::from_millis(stats.gap_ms - gap_ms);
        let start = end.saturating_sub(length);
        if start >= end {
            return;
        }
        let last = window_of(end - Duration::from_nanos(1));
        for seq in window_of(start)..=last {
            self.touch(seq, |w| w.gap = true);
        }
    }

    /// The windows changed since the last batch, from the oldest one
    /// changed to the newest one changed; `None` if none changed.
    pub fn take_batch(&mut self) -> Option<EnvelopeBatch> {
        let (from, to) = self.changed.take()?;
        let newest = self.newest?;
        let from = from.max(newest.saturating_sub(WINDOWS as u64 - 1));
        let newest = to.min(newest);
        if from > newest {
            return None;
        }
        let count = usize::try_from(newest - from + 1).unwrap_or(WINDOWS);
        let mut batch = EnvelopeBatch {
            first_seq: from,
            captured: Vec::with_capacity(count),
            sent: Vec::with_capacity(count),
            played: Vec::with_capacity(count),
            gap: Vec::with_capacity(count),
        };
        for seq in from..=newest {
            let stored = self.windows[slot(seq, WINDOWS)];
            let window = if stored.seq == seq {
                stored
            } else {
                Window::empty(seq)
            };
            batch.captured.push(level_byte(window.captured));
            batch.sent.push(level_byte(window.sent));
            batch.played.push(level_byte(window.played));
            batch.gap.push(window.gap);
        }
        Some(batch)
    }

    /// Forgets the windows changed since the last batch, without building
    /// one (nobody listens): the next batch starts from the present.
    pub fn clear_changed(&mut self) {
        self.changed = None;
    }

    /// Changes window `seq`, unless it is too old to be kept.
    fn touch(&mut self, seq: u64, change: impl FnOnce(&mut Window)) {
        if seq == EMPTY {
            return;
        }
        if let Some(newest) = self.newest
            && seq.saturating_add(WINDOWS as u64) <= newest
        {
            return;
        }
        let window = &mut self.windows[slot(seq, WINDOWS)];
        if window.seq != seq {
            *window = Window::empty(seq);
        }
        change(window);
        self.newest = Some(self.newest.map_or(seq, |newest| newest.max(seq)));
        self.changed = Some(
            self.changed
                .map_or((seq, seq), |(from, to)| (from.min(seq), to.max(seq))),
        );
    }
}

/// Slot of `index` in a ring of `len`.
fn slot(index: u64, len: usize) -> usize {
    // Below `len` by construction.
    (index % len as u64) as usize
}

impl Default for EnvelopeTrace {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for EnvelopeTrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnvelopeTrace")
            .field("newest", &self.newest)
            .field("changed", &self.changed)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "envelope_trace_tests.rs"]
mod tests;
