//! Fake voice separation: the test says what each voice holds in the blocks
//! about to be pushed, and how the separator behaves.

use std::collections::VecDeque;
use std::time::Duration;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES};
use anyvox_core::ports::separator::{SeparatorState, VoiceSeparation, VoiceSeparator};

use crate::shared::Shared;

/// Delay announced by the fake separators, in blocks.
pub const DELAY_BLOCKS: u32 = 10;

#[derive(Debug)]
struct State {
    available: bool,
    state: SeparatorState,
    /// Blocks between a push and its voices.
    lag: usize,
    opened: usize,
    open: bool,
    /// Voices of the next blocks pushed.
    said: VecDeque<[AudioBlock; 2]>,
}

/// Opens fake separators; the test's handle is a clone of it.
#[derive(Clone, Debug)]
pub struct FakeSeparation(Shared<State>);

impl FakeSeparation {
    /// Separation present, ready as soon as opened.
    pub fn new() -> Self {
        Self(Shared::new(State {
            available: true,
            state: SeparatorState::Running,
            lag: 2,
            opened: 0,
            open: false,
            said: VecDeque::new(),
        }))
    }

    /// Whether separation is present from now on.
    pub fn set_available(&self, available: bool) {
        self.0.lock().available = available;
    }

    /// State of the separators, those already open included.
    pub fn set_state(&self, state: SeparatorState) {
        self.0.lock().state = state;
    }

    /// Voices come out `blocks` after they were pushed; beyond
    /// [`DELAY_BLOCKS`] they are late.
    pub fn set_lag(&self, blocks: usize) {
        self.0.lock().lag = blocks;
    }

    /// Separators opened so far.
    pub fn opened(&self) -> usize {
        self.0.lock().opened
    }

    /// Whether a separator is open now.
    pub fn is_open(&self) -> bool {
        self.0.lock().open
    }

    /// Voices held by the next block pushed. Ignored while no separator is
    /// open; a block pushed without it is all the first voice's.
    pub fn say(&self, first: &[f32], second: &[f32]) {
        let mut state = self.0.lock();
        if state.open {
            state.said.push_back([block(first), block(second)]);
        }
    }
}

impl Default for FakeSeparation {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceSeparation for FakeSeparation {
    fn is_available(&self) -> bool {
        self.0.lock().available
    }

    fn open(&self) -> Option<Box<dyn VoiceSeparator>> {
        let mut state = self.0.lock();
        if !state.available {
            return None;
        }
        state.opened += 1;
        state.open = true;
        state.said.clear();
        Some(Box::new(FakeSeparator {
            shared: self.0.clone(),
            pushed: VecDeque::new(),
        }))
    }
}

#[derive(Debug)]
struct FakeSeparator {
    shared: Shared<State>,
    pushed: VecDeque<[AudioBlock; 2]>,
}

impl VoiceSeparator for FakeSeparator {
    fn state(&self) -> SeparatorState {
        self.shared.lock().state
    }

    fn delay(&self) -> Duration {
        BLOCK_DURATION * DELAY_BLOCKS
    }

    fn push(&mut self, block: &AudioBlock) {
        let said = self.shared.lock().said.pop_front();
        self.pushed
            .push_back(said.unwrap_or_else(|| [*block, AudioBlock::silence()]));
    }

    fn take(&mut self, voices: &mut [AudioBlock; 2]) -> bool {
        if self.pushed.len() <= self.shared.lock().lag {
            return false;
        }
        let Some(next) = self.pushed.pop_front() else {
            return false;
        };
        *voices = next;
        true
    }
}

impl Drop for FakeSeparator {
    fn drop(&mut self) {
        self.shared.lock().open = false;
    }
}

/// `samples` as one block, silence after its end.
fn block(samples: &[f32]) -> AudioBlock {
    let mut array = [0.0; BLOCK_SAMPLES];
    for (to, from) in array.iter_mut().zip(samples) {
        *to = *from;
    }
    AudioBlock::from_array(array)
}
