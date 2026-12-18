//! What a direction does with each block heard: processed on its own chain,
//! or, when people are told apart, as `people_split.rs` does.

use crate::engine::direction::{Events, OutboundDirection};
use crate::people::heard::HeardBlock;
use crate::ports::clock::Timestamp;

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
        let Some(heard) = self.hear_people(now, heard, caught_up, events) else {
            return;
        };
        self.others_peak = 0.0;
        if caught_up {
            self.process_caught_up(heard.start, &heard.block, events);
        } else if heard.missing {
            self.process_missing(now, heard.start, events);
        } else {
            self.process_block(now, heard.start, &heard.block, events);
        }
    }

    /// Plays a block of silence standing in for a late source on every
    /// voice.
    pub(super) fn pass_gap(&mut self, now: Timestamp, start: Timestamp, events: &mut Events) {
        self.play_all(now, start, 0.0, events);
    }
}
