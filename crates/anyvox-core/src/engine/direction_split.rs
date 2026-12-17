//! What a direction does with each block heard: processed whole, or handed
//! as two voices to its own chain and to its second voice's
//! ([`SecondVoice`]), which always goes first so its translation can be
//! played over this one's.
//!
//! The line telling voices apart gives blocks back later than they came:
//! a block is sent with the time it was captured, and played at the time
//! of the block that pushed it out.

use std::time::Duration;

use crate::audio::block::AudioBlock;
use crate::audio::level::Level;
use crate::engine::direction::{Events, OutboundDirection};
use crate::engine::second_voice::SecondVoice;
use crate::ports::clock::Timestamp;
use crate::separation::line::HeardBlock;

/// Longest wait for a quiet moment before the delay of a line that no
/// longer separates is caught up.
const MERGED_MAX: Duration = Duration::from_secs(10);

impl OutboundDirection {
    /// Processes a block heard, at `now`. `caught_up`: silence already stood
    /// in for it on the output, so it is sent but not played.
    pub(super) fn hear(
        &mut self,
        now: Timestamp,
        heard: HeardBlock,
        caught_up: bool,
        events: &mut Events,
    ) {
        let slot = heard.start;
        let Some(second) = self.second.as_deref_mut() else {
            self.process_heard(now, slot, &heard, caught_up, events);
            return;
        };
        let separating = second.line().is_some_and(|line| !line.is_merged());
        let Some(separated) = second.separate(heard) else {
            // The line fills up: time goes on, nothing is heard yet.
            if !caught_up {
                self.pass_gap(now, slot, events);
            }
            return;
        };
        let start = separated.start;
        let [first, other] = separated.voices;
        second.heard_peak = Level::measure(other.samples()).peak;
        // A voice not heard is silence put in its place: the detector must
        // not take it for the room's own noise.
        let other = HeardBlock {
            start,
            missing: separated.missing || is_silence(&other),
            block: other,
        };
        let first = HeardBlock {
            start,
            missing: separated.missing || (separating && is_silence(&first)),
            block: first,
        };
        second
            .direction
            .process_heard(now, slot, &other, caught_up, &mut second.events);
        self.process_heard(now, slot, &first, caught_up, events);
    }

    /// Processes one block on this direction's own chain.
    fn process_heard(
        &mut self,
        now: Timestamp,
        slot: Timestamp,
        heard: &HeardBlock,
        caught_up: bool,
        events: &mut Events,
    ) {
        if caught_up {
            self.process_caught_up(heard.start, &heard.block, events);
        } else if heard.missing {
            self.process_missing(now, heard.start, slot, events);
        } else {
            self.process_block(now, heard.start, slot, &heard.block, events);
        }
    }

    /// Plays a block of silence standing in for a late source, or for a
    /// line filling up, on both voices.
    pub(super) fn pass_gap(&mut self, now: Timestamp, start: Timestamp, events: &mut Events) {
        if let Some(second) = self.second.as_deref_mut() {
            second.heard_peak = 0.0;
            second.direction.process_gap(now, start, &mut second.events);
        }
        self.process_gap(now, start, events);
    }

    /// Ends the separation without losing a word: the voices are no longer
    /// told apart, then, once the second voice has been translated and
    /// nobody speaks (or after [`MERGED_MAX`]), what the line held back is
    /// sent at once. To be called until it returns whether it is over.
    pub(super) fn end_separation(&mut self, now: Timestamp, events: &mut Events) -> bool {
        let speaking = self.hears_speech();
        let Some(second) = self.second.as_deref_mut() else {
            return true;
        };
        second.merge(now);
        if let Some(since) = second.merged_since
            && (speaking || second.is_busy())
            && now.saturating_duration_since(since) < MERGED_MAX
        {
            return false;
        }
        second.direction.set_active(false, now, &mut second.events);
        second.heard_peak = 0.0;
        for held in second.take_held() {
            self.process_caught_up(held.start, &held.block, events);
        }
        true
    }

    /// The second voice, if separation was ever on.
    pub(super) fn second(&self) -> Option<&SecondVoice> {
        self.second.as_deref()
    }

    /// The second voice's chain, for what concerns every chain.
    pub(super) fn second_direction(&self) -> Option<&OutboundDirection> {
        self.second().map(|second| &second.direction)
    }
}

fn is_silence(block: &AudioBlock) -> bool {
    block.samples().iter().all(|sample| *sample == 0.0)
}
