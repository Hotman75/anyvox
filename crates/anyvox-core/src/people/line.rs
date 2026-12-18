//! Sound held back until who speaks is known, then handed out block by
//! block with the voice of its person.
//!
//! Each block keeps the time it was captured, so latency still counts from
//! the speech itself.

use std::collections::VecDeque;

use crate::people::grouping::Grouping;
use crate::people::voices::free_voice;
use crate::ports::separator::SeparatorState;
use crate::ports::voice_print::{PRINT_BLOCKS, VoicePrinter};
use crate::separation::line::HeardBlock;

/// Blocks without their print from which the computer does not keep up
/// (2 s; a print takes a quarter of a second to fill).
const LATE_BLOCKS: usize = 200;

/// The line, its printer and the people heard.
#[derive(Debug)]
pub struct PeopleLine {
    printer: Box<dyn VoicePrinter>,
    grouping: Grouping,
    /// Voice of each person, in order of appearance.
    voices: Vec<usize>,
    /// Blocks held back, oldest first.
    held: VecDeque<HeardBlock>,
    /// Blocks whose print is not there yet.
    unprinted: usize,
    /// Prints whose blocks were handed out.
    handed: usize,
}

impl PeopleLine {
    /// A line around a printer already [`SeparatorState::Running`].
    pub fn new(printer: Box<dyn VoicePrinter>) -> Self {
        Self {
            printer,
            grouping: Grouping::new(),
            voices: Vec::new(),
            held: VecDeque::new(),
            unprinted: 0,
            handed: 0,
        }
    }

    /// Takes the next block heard; gives to `hand` those whose person is
    /// now known, oldest first, with the person's voice.
    pub fn push(&mut self, heard: HeardBlock, mut hand: impl FnMut(usize, HeardBlock)) {
        self.printer.push(&heard.block);
        self.held.push_back(heard);
        self.unprinted += 1;
        while let Some(print) = self.printer.take() {
            self.unprinted = self.unprinted.saturating_sub(PRINT_BLOCKS);
            for step in self.grouping.push(print).into_iter().flatten() {
                let voice = self.voice(step.person);
                let blocks = (step.until - self.handed) * PRINT_BLOCKS;
                self.handed = step.until;
                for heard in self.held.drain(..blocks.min(self.held.len())) {
                    hand(voice, heard);
                }
            }
        }
    }

    /// Voice of `person`, chosen the first time. Until the first person is
    /// known, the first voice, which then costs nothing: nobody spoke.
    fn voice(&mut self, person: usize) -> usize {
        while self.voices.len() <= person {
            let next = self.voices.len();
            let pitch = self.grouping.pitch(next);
            if !self.grouping.knows(next) {
                return 0;
            }
            self.voices
                .push(free_voice(pitch, &self.voices).unwrap_or(0));
        }
        self.voices[person]
    }

    /// Voice of the person who speaks now.
    pub fn current_voice(&mut self) -> usize {
        self.voice(self.grouping.now())
    }

    /// Whether the prints come too late for this computer.
    pub fn is_too_slow(&self) -> bool {
        self.unprinted > LATE_BLOCKS
    }

    /// Whether the printer stopped for good.
    pub fn has_failed(&self) -> bool {
        self.printer.state() == SeparatorState::Failed
    }

    /// Empties the line: the blocks still held back, oldest first.
    pub fn into_held(self) -> impl Iterator<Item = HeardBlock> {
        self.held.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::block::AudioBlock;
    use crate::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES};
    use crate::ports::clock::Timestamp;
    use crate::ports::voice_print::VoicePrint;

    /// Prints of the voice whose number is the sound's level in tenths.
    #[derive(Debug, Default)]
    struct ByLevel {
        blocks: usize,
        level: f32,
        ready: VecDeque<VoicePrint>,
        stuck: bool,
    }

    impl VoicePrinter for ByLevel {
        fn state(&self) -> SeparatorState {
            SeparatorState::Running
        }

        fn push(&mut self, block: &AudioBlock) {
            self.blocks += 1;
            self.level = block.samples()[0];
            if self.blocks.is_multiple_of(PRINT_BLOCKS) {
                let mut values = vec![0.0; 10];
                values[(self.level * 10.0).round() as usize] = 1.0;
                self.ready.push_back(VoicePrint {
                    values,
                    level: self.level,
                    pitch: Some(self.level * 1_000.0),
                });
            }
        }

        fn take(&mut self) -> Option<VoicePrint> {
            (!self.stuck).then(|| self.ready.pop_front()).flatten()
        }
    }

    fn heard(index: usize, level: f32) -> HeardBlock {
        HeardBlock {
            start: Timestamp::from_origin(BLOCK_DURATION * index as u32),
            missing: false,
            block: AudioBlock::from_array([level; BLOCK_SAMPLES]),
        }
    }

    #[test]
    fn every_block_goes_out_once_in_order_to_its_person() {
        let mut line = PeopleLine::new(Box::new(ByLevel::default()));
        let mut out = Vec::new();
        // A high voice, then a deep one.
        for index in 0..1_000 {
            let level = if index < 500 { 0.3 } else { 0.1 };
            line.push(heard(index, level), |voice, block| out.push((voice, block)));
        }
        assert_eq!(line.current_voice(), 0);
        let held: Vec<_> = line.into_held().collect();
        assert_eq!(held.len(), 2 * PRINT_BLOCKS);
        for (index, (_, block)) in out.iter().enumerate() {
            assert_eq!(block.start, heard(index, 0.0).start);
        }
        let changed = 500 - 2 * PRINT_BLOCKS;
        assert!(out[..changed].iter().all(|(voice, _)| *voice == 2));
        assert!(out[changed..].iter().all(|(voice, _)| *voice == 0));
    }

    #[test]
    fn a_computer_that_does_not_keep_up_is_told() {
        let mut line = PeopleLine::new(Box::new(ByLevel {
            stuck: true,
            ..ByLevel::default()
        }));
        for index in 0..=LATE_BLOCKS {
            assert!(!line.is_too_slow());
            line.push(heard(index, 0.1), |_, _| panic!("nothing is known"));
        }
        assert!(line.is_too_slow());
    }
}
