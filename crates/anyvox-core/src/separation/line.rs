//! Line of constant delay around a separator: a block goes in, the block
//! heard that long ago comes out as two voices.
//!
//! Each block keeps the time it was captured, so latency still counts from
//! the speech itself. A block whose voices are not ready when its turn comes
//! goes out as heard, on the first voice alone: nothing is lost nor delayed
//! further. When that happens too much the separator is too slow for this
//! computer ([`SeparationLine::is_too_slow`]).
//!
//! Once merged ([`SeparationLine::merge`]) the line no longer separates but
//! keeps its delay, until its owner takes what it holds
//! ([`SeparationLine::drain`]) at a quiet moment.

use std::collections::VecDeque;

use crate::audio::block::AudioBlock;
use crate::audio::format::BLOCK_DURATION;
use crate::ports::clock::Timestamp;
use crate::ports::separator::{SeparatorState, VoiceSeparator};
use crate::separation::presence::Presence;

/// What a late block adds to the lateness; a block on time removes 1.
const LATE_WEIGHT: u32 = 10;

/// Lateness from which the separator is too slow (2 s late in all, with
/// nothing on time in between).
const LATE_LIMIT: u32 = 2_000;

/// A block going through the line.
#[derive(Clone, Debug, PartialEq)]
pub struct HeardBlock {
    /// When its capture began.
    pub start: Timestamp,
    /// Silence standing in for a source gone: not something heard.
    pub missing: bool,
    /// Its sound.
    pub block: AudioBlock,
}

/// A block coming out of the line.
#[derive(Clone, Debug, PartialEq)]
pub struct SeparatedBlock {
    /// When its capture began.
    pub start: Timestamp,
    /// As [`HeardBlock::missing`].
    pub missing: bool,
    /// The two voices; everything is on the first when not separated.
    pub voices: [AudioBlock; 2],
}

/// The line and its separator.
#[derive(Debug)]
pub struct SeparationLine {
    separator: Option<Box<dyn VoiceSeparator>>,
    /// Blocks held back, oldest first.
    held: VecDeque<HeardBlock>,
    /// How many blocks are held back.
    delay: usize,
    /// Voices ready before their turn, oldest first.
    ready: VecDeque<[AudioBlock; 2]>,
    /// Voices still to come for blocks already gone out as heard.
    overdue: usize,
    presence: Presence,
    lateness: u32,
}

impl SeparationLine {
    /// A line around a separator already [`SeparatorState::Running`].
    pub fn new(separator: Box<dyn VoiceSeparator>) -> Self {
        let blocks = separator
            .delay()
            .as_nanos()
            .div_ceil(BLOCK_DURATION.as_nanos());
        Self {
            separator: Some(separator),
            held: VecDeque::new(),
            delay: usize::try_from(blocks).unwrap_or(usize::MAX),
            ready: VecDeque::new(),
            overdue: 0,
            presence: Presence::new(),
            lateness: 0,
        }
    }

    /// Takes the next block heard and gives back the one whose turn has
    /// come; `None` while the line fills up.
    pub fn push(&mut self, heard: HeardBlock) -> Option<SeparatedBlock> {
        if let Some(separator) = self.separator.as_mut() {
            separator.push(&heard.block);
        }
        self.held.push_back(heard);
        self.collect();
        if self.held.len() <= self.delay {
            return None;
        }
        let due = self.held.pop_front()?;
        let voices = match self.ready.pop_front() {
            Some(mut voices) => {
                self.lateness = self.lateness.saturating_sub(1);
                self.presence.apply(&mut voices);
                voices
            }
            None => {
                if self.separator.is_some() {
                    self.overdue += 1;
                    self.lateness = self.lateness.saturating_add(LATE_WEIGHT);
                }
                [due.block, AudioBlock::silence()]
            }
        };
        Some(SeparatedBlock {
            start: due.start,
            missing: due.missing,
            voices,
        })
    }

    /// Reads the voices ready, dropping those of blocks already gone out.
    fn collect(&mut self) {
        let Some(separator) = self.separator.as_mut() else {
            return;
        };
        let mut voices = [AudioBlock::silence(), AudioBlock::silence()];
        while separator.take(&mut voices) {
            if self.overdue > 0 {
                self.overdue -= 1;
            } else {
                self.ready.push_back(voices);
            }
        }
    }

    /// Whether the separator keeps missing its turn.
    pub fn is_too_slow(&self) -> bool {
        self.lateness >= LATE_LIMIT
    }

    /// Whether the separator stopped for good.
    pub fn has_failed(&self) -> bool {
        self.separator
            .as_ref()
            .is_some_and(|s| s.state() == SeparatorState::Failed)
    }

    /// Stops separating: everything goes on the first voice from now on,
    /// with the same delay.
    pub fn merge(&mut self) {
        self.separator = None;
        self.ready.clear();
        self.overdue = 0;
        self.lateness = 0;
    }

    /// Whether the line no longer separates.
    pub fn is_merged(&self) -> bool {
        self.separator.is_none()
    }

    /// Empties the line: the blocks it held back, oldest first, as heard.
    pub fn drain(&mut self) -> impl Iterator<Item = HeardBlock> + '_ {
        self.ready.clear();
        self.held.drain(..)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::audio::format::BLOCK_SAMPLES;

    /// Puts each block on the first voice and half of it on the second,
    /// `lag` blocks after it was pushed.
    #[derive(Debug)]
    struct Halves {
        pushed: VecDeque<AudioBlock>,
        lag: usize,
        failed: bool,
    }

    impl VoiceSeparator for Halves {
        fn state(&self) -> SeparatorState {
            if self.failed {
                SeparatorState::Failed
            } else {
                SeparatorState::Running
            }
        }

        fn delay(&self) -> Duration {
            BLOCK_DURATION * 5
        }

        fn push(&mut self, block: &AudioBlock) {
            self.pushed.push_back(*block);
        }

        fn take(&mut self, voices: &mut [AudioBlock; 2]) -> bool {
            if self.pushed.len() <= self.lag {
                return false;
            }
            let Some(block) = self.pushed.pop_front() else {
                return false;
            };
            voices[1] = flat(block.samples()[0] / 2.0);
            voices[0] = block;
            true
        }
    }

    fn line(lag: usize) -> SeparationLine {
        SeparationLine::new(Box::new(Halves {
            pushed: VecDeque::new(),
            lag,
            failed: false,
        }))
    }

    fn flat(amplitude: f32) -> AudioBlock {
        AudioBlock::from_array([amplitude; BLOCK_SAMPLES])
    }

    fn level(index: u32) -> f32 {
        0.1 + index as f32 * 1e-4
    }

    fn heard(index: u32) -> HeardBlock {
        HeardBlock {
            start: Timestamp::from_origin(BLOCK_DURATION * index),
            missing: false,
            block: flat(level(index)),
        }
    }

    #[test]
    fn gives_back_each_block_once_after_a_constant_delay() {
        let mut line = line(3);
        for index in 0..5 {
            assert_eq!(line.push(heard(index)), None);
        }
        for index in 5..100 {
            let out = line.push(heard(index)).expect("the line is full");
            let turn = index - 5;
            assert_eq!(out.start, heard(turn).start);
            assert_eq!(out.voices, [flat(level(turn)), flat(level(turn) / 2.0)]);
        }
        assert!(!line.is_too_slow());
    }

    #[test]
    fn a_late_separator_never_delays_nor_loses_anything() {
        let mut line = line(8);
        for index in 0..5 {
            line.push(heard(index));
        }
        for index in 5..100 {
            let out = line.push(heard(index)).expect("the line is full");
            assert_eq!(
                out.voices,
                [flat(level(index - 5)), AudioBlock::silence()],
                "as heard"
            );
        }
        assert!(!line.is_too_slow(), "one second late is forgiven");
        for index in 100..300 {
            line.push(heard(index));
        }
        assert!(line.is_too_slow());
    }

    #[test]
    fn voices_coming_too_late_never_shift_the_next_ones() {
        let mut line = line(8);
        for index in 0..20 {
            line.push(heard(index));
        }
        // The separator catches up.
        line.separator = line.separator.take().map(|_| {
            let late = (12..20).map(|index| heard(index).block).collect();
            Box::new(Halves {
                pushed: late,
                lag: 2,
                failed: false,
            }) as Box<dyn VoiceSeparator>
        });
        for index in 20..60 {
            let out = line.push(heard(index)).expect("the line is full");
            let turn = index - 5;
            assert_eq!(out.voices[1], flat(level(turn) / 2.0), "block {turn}");
        }
    }

    #[test]
    fn merged_it_gives_back_what_was_heard_then_what_it_holds() {
        let mut line = line(3);
        for index in 0..10 {
            line.push(heard(index));
        }
        line.merge();
        assert!(line.is_merged());
        let out = line.push(heard(10)).expect("the line is full");
        assert_eq!(out.voices, [flat(level(5)), AudioBlock::silence()]);
        let rest: Vec<HeardBlock> = line.drain().collect();
        assert_eq!(rest, (6..11).map(heard).collect::<Vec<_>>());
    }

    #[test]
    fn a_separator_that_stopped_is_told_at_once() {
        let line = SeparationLine::new(Box::new(Halves {
            pushed: VecDeque::new(),
            lag: 0,
            failed: true,
        }));
        assert!(line.has_failed());
    }
}
