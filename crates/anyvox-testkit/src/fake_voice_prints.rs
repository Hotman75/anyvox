//! Fake voice prints: the test says who speaks in the blocks about to be
//! pushed, and how the printer behaves.

use std::collections::VecDeque;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::ports::voice_print::{
    HowHigh, PRINT_BLOCKS, PrinterState, VoicePrint, VoicePrinter, VoicePrints,
};

use crate::shared::Shared;

/// People the fake can tell apart.
const PEOPLE: usize = 8;

#[derive(Debug)]
struct State {
    available: bool,
    state: PrinterState,
    /// Prints worked out but not handed out yet, at least.
    lag: usize,
    opened: usize,
    open: bool,
    speaker: usize,
}

/// Opens fake printers; the test's handle is a clone of it.
#[derive(Clone, Debug)]
pub struct FakeVoicePrints(Shared<State>);

impl FakeVoicePrints {
    /// Prints present, ready as soon as opened; person 0 speaks.
    pub fn new() -> Self {
        Self(Shared::new(State {
            available: true,
            state: PrinterState::Running,
            lag: 0,
            opened: 0,
            open: false,
            speaker: 0,
        }))
    }

    /// Whether prints are present from now on.
    pub fn set_available(&self, available: bool) {
        self.0.lock().available = available;
    }

    /// State of the printers, those already open included.
    pub fn set_state(&self, state: PrinterState) {
        self.0.lock().state = state;
    }

    /// Prints come out `prints` later than they could.
    pub fn set_lag(&self, prints: usize) {
        self.0.lock().lag = prints;
    }

    /// Printers opened so far.
    pub fn opened(&self) -> usize {
        self.0.lock().opened
    }

    /// Whether a printer is open now.
    pub fn is_open(&self) -> bool {
        self.0.lock().open
    }

    /// Person `person` speaks in the blocks pushed from now on. Even
    /// numbers have a deep voice, odd ones a high voice.
    pub fn set_speaker(&self, person: usize) {
        assert!(person < PEOPLE, "the fake knows {PEOPLE} people");
        self.0.lock().speaker = person;
    }
}

impl Default for FakeVoicePrints {
    fn default() -> Self {
        Self::new()
    }
}

impl VoicePrints for FakeVoicePrints {
    fn is_available(&self) -> bool {
        self.0.lock().available
    }

    fn open(&self) -> Option<Box<dyn VoicePrinter>> {
        let mut state = self.0.lock();
        if !state.available {
            return None;
        }
        state.opened += 1;
        state.open = true;
        Some(Box::new(FakePrinter {
            shared: self.0.clone(),
            blocks: 0,
            power: 0.0,
            ready: VecDeque::new(),
        }))
    }
}

#[derive(Debug)]
struct FakePrinter {
    shared: Shared<State>,
    /// Blocks pushed since the last print, and the sum of their powers.
    blocks: usize,
    power: f32,
    ready: VecDeque<VoicePrint>,
}

impl VoicePrinter for FakePrinter {
    fn how_high(&self) -> HowHigh {
        |_, octaves| 4.0 * octaves
    }

    fn state(&self) -> PrinterState {
        self.shared.lock().state
    }

    fn push(&mut self, block: &AudioBlock) {
        let samples = block.samples();
        self.power += samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        self.blocks += 1;
        if self.blocks < PRINT_BLOCKS {
            return;
        }
        let speaker = self.shared.lock().speaker;
        let mut values = vec![0.0; PEOPLE];
        values[speaker] = 1.0;
        self.ready.push_back(VoicePrint {
            values,
            level: (self.power / PRINT_BLOCKS as f32).sqrt(),
            pitch: Some(if speaker.is_multiple_of(2) {
                110.0
            } else {
                220.0
            }),
        });
        self.blocks = 0;
        self.power = 0.0;
    }

    fn take(&mut self) -> Option<VoicePrint> {
        if self.ready.len() <= self.shared.lock().lag {
            return None;
        }
        self.ready.pop_front()
    }
}

impl Drop for FakePrinter {
    fn drop(&mut self) {
        self.shared.lock().open = false;
    }
}
