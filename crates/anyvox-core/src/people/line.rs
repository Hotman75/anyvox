//! Sound held back until who speaks is known, then handed out block by
//! block with the voice of its person.
//!
//! A person keeps the voice given first: their first words also wait for
//! what it takes to choose it, and for the printer getting ready. Were they
//! handed out with another voice meanwhile, one person would be heard as
//! two, and the sentence cut between two sessions.
//!
//! Each block keeps the time it was captured, so latency still counts from
//! the speech itself.

use std::collections::VecDeque;

use crate::audio::level::Level;
use crate::people::grouping::{Attributed, Grouping, QUIET};
use crate::people::heard::HeardBlock;
use crate::people::register::Register;
use crate::people::voices::{suits, voice_for};
use crate::ports::voice_print::{PRINT_BLOCKS, PrinterState, VoicePrinter};

/// Blocks without their print from which the computer does not keep up
/// (2 s; a print takes a quarter of a second to fill).
const LATE_BLOCKS: usize = 200;
/// Blocks what is said waits for the printer to get ready (5 s; about one is
/// usual).
const UNREADY_BLOCKS: usize = 500;
/// Prints held back at most, pauses included, for a person's voice to be
/// chosen: they may have said one word and stopped.
const CHOOSING: usize = 10;

/// The voice a person has.
#[derive(Clone, Copy, Debug)]
struct Given {
    voice: usize,
    /// Whether it is for good: said too little, the person may yet prove to
    /// need one of the other kind.
    for_good: bool,
}

/// The line, its printer and the people heard.
#[derive(Debug)]
pub struct PeopleLine {
    printer: Box<dyn VoicePrinter>,
    grouping: Grouping,
    /// Voice of each person, in order of appearance, once they were heard
    /// with it.
    voices: Vec<Option<Given>>,
    /// Blocks held back, oldest first.
    held: VecDeque<HeardBlock>,
    /// Blocks already handed out whose person is not known yet.
    ahead: usize,
    /// Blocks heard since the first sound the printer was not ready for, or
    /// had too much to catch up for.
    waited: usize,
    /// Whether it took too long: nothing waits until it has caught up.
    late: bool,
    /// Blocks whose print is not there yet.
    unprinted: usize,
    /// How many there were when the printer became ready: it has them to
    /// catch up.
    unready: usize,
    /// Blocks heard since.
    ready_for: usize,
    /// Who said what is held back, once known.
    said: VecDeque<Attributed>,
    /// Prints received.
    printed: usize,
    /// Prints whose blocks were handed out.
    handed: usize,
}

impl PeopleLine {
    /// A line around a printer just opened, ready or not.
    pub fn new(printer: Box<dyn VoicePrinter>) -> Self {
        Self {
            grouping: Grouping::new(printer.how_high()),
            printer,
            voices: Vec::new(),
            held: VecDeque::new(),
            ahead: 0,
            waited: 0,
            late: false,
            unprinted: 0,
            unready: 0,
            ready_for: 0,
            said: VecDeque::new(),
            printed: 0,
            handed: 0,
        }
    }

    /// Takes the next block heard; gives to `hand` those whose person is
    /// now known, oldest first, with the person's voice.
    pub fn push(&mut self, heard: HeardBlock, mut hand: impl FnMut(usize, HeardBlock)) {
        self.printer.push(&heard.block);
        let audible = Level::measure(heard.block.samples()).rms >= QUIET;
        self.held.push_back(heard);
        self.unprinted += 1;
        let ready = self.is_ready();
        if ready {
            self.ready_for += 1;
        } else {
            self.unready = self.unprinted;
        }
        if !ready || self.unprinted > LATE_BLOCKS {
            self.waited += usize::from(audible || self.waited > 0);
            self.late |= self.waited > UNREADY_BLOCKS;
        }
        while let Some(print) = self.printer.take() {
            self.unprinted = self.unprinted.saturating_sub(PRINT_BLOCKS);
            self.printed += 1;
            self.said
                .extend(self.grouping.push(print).into_iter().flatten());
            while let Some(step) = self.said.front().copied() {
                if !self.can_choose(step.person) {
                    break;
                }
                self.said.pop_front();
                self.hand_out(step, &mut hand);
            }
        }
        if ready && self.unprinted <= PRINT_BLOCKS {
            self.late = false;
        }
        let kept = match (self.late, ready) {
            (true, _) => 0,
            // Silence only: what is said waits for less.
            (false, false) => UNREADY_BLOCKS,
            (false, true) => usize::MAX,
        };
        while self.held.len() > kept {
            if let Some(heard) = self.held.pop_front() {
                self.ahead += 1;
                hand(0, heard);
            }
        }
    }

    /// Hands out the blocks of `step`, except those that already were.
    fn hand_out(&mut self, step: Attributed, hand: &mut impl FnMut(usize, HeardBlock)) {
        let theirs = self.grouping.holds_words_of(step.person, step.until);
        let voice = self.voice(step.person, theirs);
        self.grouping.forget_lone();
        let blocks = (step.until - self.handed) * PRINT_BLOCKS;
        self.handed = step.until;
        let already = blocks.min(self.ahead);
        self.ahead -= already;
        for heard in self.held.drain(..(blocks - already).min(self.held.len())) {
            hand(voice, heard);
        }
    }

    /// Whether the voice of `person` is chosen, can be, or must be by now.
    fn can_choose(&self, person: usize) -> bool {
        self.given(person).is_some_and(|given| given.for_good)
            || self.printed - self.handed >= CHOOSING
            || match self.grouping.register(person) {
                Some(register) => register.is_settled(),
                // A lone sound is often the end of a word followed by a
                // pause: what comes next goes with it, or the session would
                // be sent a sentence with a hole.
                None => self.grouping.lone().is_none(),
            }
    }

    fn given(&self, person: usize) -> Option<Given> {
        self.voices.get(person).copied().flatten()
    }

    /// Voice of `person`, chosen for good once they said enough: after a
    /// single word, the next ones may still correct it, but only for one of
    /// the other kind. Nobody else is given it meanwhile. Not for good
    /// either for what came before their words (not `theirs`): these still
    /// wait, and more is learnt meanwhile.
    fn voice(&mut self, person: usize, theirs: bool) -> usize {
        let given = self.given(person);
        if let Some(Given {
            voice,
            for_good: true,
        }) = given
        {
            return voice;
        }
        let register = self.grouping.register(person);
        let high = register
            .or(self.grouping.lone())
            .is_some_and(Register::is_high);
        let voice = match given {
            Some(given) if suits(high, given.voice) => given.voice,
            _ => voice_for(high, &self.voices_of_others(person)),
        };
        if let Some(register) = register {
            let for_good = theirs && register.is_enough();
            self.voices.resize(self.voices.len().max(person + 1), None);
            self.voices[person] = Some(Given { voice, for_good });
        }
        voice
    }

    fn voices_of_others(&self, person: usize) -> Vec<usize> {
        let others = self.voices.iter().enumerate();
        others
            .filter(|(other, _)| *other != person)
            .filter_map(|(_, given)| given.map(|given| given.voice))
            .collect()
    }

    /// Whether the prints come too late for this computer. Those it was not
    /// ready for must be caught up at half as fast again as they are heard.
    pub fn is_too_slow(&self) -> bool {
        let behind = self.unready.saturating_sub(self.ready_for / 2);
        self.is_ready() && self.unprinted > LATE_BLOCKS + behind
    }

    /// Whether people are told apart: not while the printer gets ready, nor
    /// until it has caught up when that took too long.
    pub fn tells_apart(&self) -> bool {
        self.is_ready() && !self.late
    }

    fn is_ready(&self) -> bool {
        self.printer.state() != PrinterState::Preparing
    }

    /// Whether the printer stopped for good.
    pub fn has_failed(&self) -> bool {
        self.printer.state() == PrinterState::Failed
    }

    /// Ends the line: gives to `hand` the blocks still held back, oldest
    /// first, those not attributed yet with the voice of who speaks now.
    pub fn finish(mut self, mut hand: impl FnMut(usize, HeardBlock)) {
        while let Some(step) = self.said.pop_front() {
            self.hand_out(step, &mut hand);
        }
        let voice = self.voice(self.grouping.now(), true);
        for heard in self.held {
            hand(voice, heard);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::audio::block::AudioBlock;
    use crate::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES};
    use crate::ports::clock::Timestamp;
    use crate::ports::voice_print::{HowHigh, VoicePrint};

    /// Prints of the voice whose number is the sound's level in tenths.
    #[derive(Debug, Default)]
    struct ByLevel {
        blocks: usize,
        level: f32,
        ready: VecDeque<VoicePrint>,
        stuck: bool,
        preparing: Arc<AtomicBool>,
    }

    impl VoicePrinter for ByLevel {
        fn how_high(&self) -> HowHigh {
            |_, octaves| octaves
        }

        fn state(&self) -> PrinterState {
            if self.preparing.load(Ordering::Relaxed) {
                PrinterState::Preparing
            } else {
                PrinterState::Running
            }
        }

        fn push(&mut self, block: &AudioBlock) {
            self.blocks += 1;
            self.level = block.samples()[0];
            if self.blocks.is_multiple_of(PRINT_BLOCKS) {
                let mut values = vec![0.0; 20];
                values[(self.level * 20.0).round() as usize] = 1.0;
                self.ready.push_back(VoicePrint {
                    values,
                    level: self.level,
                    pitch: Some(self.level * 1_000.0),
                });
            }
        }

        fn take(&mut self) -> Option<VoicePrint> {
            let held_up = self.stuck || self.preparing.load(Ordering::Relaxed);
            (!held_up).then(|| self.ready.pop_front()).flatten()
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
        assert_eq!(out.len(), 1_000 - 2 * PRINT_BLOCKS);
        line.finish(|voice, block| out.push((voice, block)));
        assert_eq!(out.len(), 1_000);
        for (index, (_, block)) in out.iter().enumerate() {
            assert_eq!(block.start, heard(index, 0.0).start);
        }
        let changed = 500 - 2 * PRINT_BLOCKS;
        assert!(out[..changed].iter().all(|(voice, _)| *voice == 2));
        assert!(out[changed..].iter().all(|(voice, _)| *voice == 0));
    }

    #[test]
    fn someone_back_after_a_word_still_has_their_voice() {
        // Levels 0.1 and 0.15 are two deep voices.
        let mut line = PeopleLine::new(Box::new(ByLevel::default()));
        let mut out = Vec::new();
        let (word, answer, end) = (2 * PRINT_BLOCKS, 12 * PRINT_BLOCKS, 22 * PRINT_BLOCKS);
        hear(&mut line, 0..word, 0.1, &mut out);
        hear(&mut line, word..answer, 0.15, &mut out);
        hear(&mut line, answer..end, 0.1, &mut out);
        line.finish(|voice, block| out.push((voice, block)));
        let all = |blocks: &[(usize, HeardBlock)], voice| blocks.iter().all(|(v, _)| *v == voice);
        assert!(all(&out[..word], 0));
        // A person begins two prints early, and is known one print late.
        assert!(all(&out[word + PRINT_BLOCKS..answer - 2 * PRINT_BLOCKS], 1));
        assert!(all(&out[answer..], 0));
    }

    #[test]
    fn someone_silent_after_a_word_is_not_waited_for() {
        let mut line = PeopleLine::new(Box::new(ByLevel::default()));
        let mut out = Vec::new();
        // Half a second of a high voice (300 Hz), then nothing.
        for index in 0..400 {
            let level = if index < 2 * PRINT_BLOCKS { 0.3 } else { 0.0 };
            line.push(heard(index, level), |voice, _| out.push(voice));
        }
        assert!(out.len() >= 400 - CHOOSING * PRINT_BLOCKS);
        assert!(out.iter().all(|voice| *voice == 2));
    }

    #[test]
    fn a_lone_sound_has_a_voice_like_its_own() {
        let mut line = PeopleLine::new(Box::new(ByLevel::default()));
        let mut out = Vec::new();
        for index in 0..400 {
            let level = if index < PRINT_BLOCKS { 0.3 } else { 0.0 };
            line.push(heard(index, level), |voice, _| out.push(voice));
        }
        assert!(out[..PRINT_BLOCKS].iter().all(|voice| *voice == 2));
    }

    #[test]
    fn the_end_of_a_word_goes_out_with_what_follows() {
        let mut line = PeopleLine::new(Box::new(ByLevel::default()));
        let mut out = Vec::new();
        let (word, pause) = (PRINT_BLOCKS, 3 * PRINT_BLOCKS);
        hear(&mut line, 0..word, 0.3, &mut out);
        hear(&mut line, word..pause, 0.0, &mut out);
        hear(&mut line, pause..pause + 3 * PRINT_BLOCKS, 0.3, &mut out);
        assert!(out.is_empty(), "the voice is not chosen yet");
        let end = pause + 12 * PRINT_BLOCKS;
        hear(&mut line, pause + 3 * PRINT_BLOCKS..end, 0.3, &mut out);
        assert!(out.len() >= end - 3 * PRINT_BLOCKS);
        assert!(out.iter().all(|(voice, _)| *voice == 2));
    }

    #[test]
    fn a_noise_long_before_does_not_hurry_the_choice() {
        // Closer, the noise is heard as the beginning of the words.
        for silence in 6..40 {
            let mut line = PeopleLine::new(Box::new(ByLevel::default()));
            let mut out = Vec::new();
            let begins = (1 + silence) * PRINT_BLOCKS;
            hear(&mut line, 0..PRINT_BLOCKS, 0.3, &mut out);
            hear(&mut line, PRINT_BLOCKS..begins, 0.0, &mut out);
            // Nothing clear: between deep and high.
            let enough = begins + 8 * PRINT_BLOCKS;
            hear(&mut line, begins..enough - 1, 0.165, &mut out);
            assert!(out.len() <= begins, "{silence}: not chosen yet");
            assert!(!line.given(0).is_some_and(|given| given.for_good));
        }
    }

    /// Hears `level` from the block `from` on until `blocks` were heard.
    fn hear(
        line: &mut PeopleLine,
        blocks: std::ops::Range<usize>,
        level: f32,
        out: &mut Vec<(usize, HeardBlock)>,
    ) {
        for index in blocks {
            line.push(heard(index, level), |voice, block| out.push((voice, block)));
        }
    }

    fn getting_ready() -> (PeopleLine, Arc<AtomicBool>) {
        let preparing = Arc::new(AtomicBool::new(true));
        let line = PeopleLine::new(Box::new(ByLevel {
            preparing: Arc::clone(&preparing),
            ..ByLevel::default()
        }));
        (line, preparing)
    }

    #[test]
    fn what_is_said_waits_for_the_printer_but_not_endlessly() {
        let (mut line, preparing) = getting_ready();
        let mut out = Vec::new();
        // Silence does not count.
        hear(&mut line, 0..2_000, 0.0, &mut out);
        assert_eq!(out.len(), 2_000 - UNREADY_BLOCKS);
        hear(&mut line, 2_000..2_500, 0.3, &mut out);
        assert_eq!(out.len(), 2_000, "all that was said waits");
        hear(&mut line, 2_500..2_610, 0.3, &mut out);
        assert_eq!(out.len(), 2_610, "too long");
        assert!(!line.tells_apart() && !line.is_too_slow());

        preparing.store(false, Ordering::Relaxed);
        hear(&mut line, 2_610..3_210, 0.3, &mut out);
        assert!(line.tells_apart());
        line.finish(|voice, block| out.push((voice, block)));
        assert_eq!(out.len(), 3_210);
        for (index, (_, block)) in out.iter().enumerate() {
            assert_eq!(block.start, heard(index, 0.0).start);
        }
        assert!(out[..2_610].iter().all(|(voice, _)| *voice == 0));
        assert!(out[2_650..].iter().all(|(voice, _)| *voice == 2));
    }

    #[test]
    fn what_is_said_does_not_wait_endlessly_for_the_catching_up() {
        let (mut line, preparing) = getting_ready();
        let mut out = Vec::new();
        hear(&mut line, 0..2_000, 0.0, &mut out);
        // Ready, but still at the silence heard meanwhile.
        preparing.store(false, Ordering::Relaxed);
        line.printer = Box::new(ByLevel {
            stuck: true,
            ..ByLevel::default()
        });
        hear(&mut line, 2_000..2_500, 0.3, &mut out);
        assert!(out.len() <= 2_000, "all that was said waits");
        hear(&mut line, 2_500..2_510, 0.3, &mut out);
        assert_eq!(out.len(), 2_510, "too long");
    }

    #[test]
    fn ready_in_time_everything_has_the_right_voice() {
        let (mut line, preparing) = getting_ready();
        let mut out = Vec::new();
        hear(&mut line, 0..400, 0.3, &mut out);
        assert!(out.is_empty());
        preparing.store(false, Ordering::Relaxed);
        hear(&mut line, 400..500, 0.3, &mut out);
        line.finish(|voice, block| out.push((voice, block)));
        assert_eq!(out.len(), 500);
        assert!(out.iter().all(|(voice, _)| *voice == 2));
    }

    #[test]
    fn catching_up_is_not_being_too_slow() {
        let (mut line, preparing) = getting_ready();
        hear(&mut line, 0..490, 0.3, &mut Vec::new());
        preparing.store(false, Ordering::Relaxed);
        line.unprinted = 490;
        assert!(!line.is_too_slow());
        line.ready_for = 490;
        line.unprinted = 300;
        assert!(!line.is_too_slow());
        line.unprinted = 490;
        assert!(line.is_too_slow());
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
