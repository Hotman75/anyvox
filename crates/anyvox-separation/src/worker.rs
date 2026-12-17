//! The separator's own thread: it loads the model, then computes away from
//! the engine, which only hands over blocks and collects voices.

use std::fmt;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::BLOCK_DURATION;
use anyvox_core::ports::separator::{SeparatorState, VoiceSeparator};

use crate::model::{ModelError, TwoVoices};
use crate::stream::{BlockStream, DELAY_BLOCKS};

/// Computing time allowed for each step: a whole step (250 ms), since a
/// computer that needs more falls further and further behind.
const COMPUTING_BLOCKS: usize = 25;

/// One model loads at a time, however often the option is switched.
static LOADING: Mutex<()> = Mutex::new(());

/// State shared with the thread.
#[derive(Clone, Debug)]
struct SharedState(Arc<AtomicU8>);

impl SharedState {
    const PREPARING: u8 = 0;
    const RUNNING: u8 = 1;
    const FAILED: u8 = 2;

    fn new() -> Self {
        Self(Arc::new(AtomicU8::new(Self::PREPARING)))
    }

    fn set(&self, state: u8) {
        self.0.store(state, Ordering::Release);
    }

    /// Whether the engine let go of the separator.
    fn is_abandoned(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }

    fn get(&self) -> SeparatorState {
        match self.0.load(Ordering::Acquire) {
            Self::PREPARING => SeparatorState::Preparing,
            Self::RUNNING => SeparatorState::Running,
            _ => SeparatorState::Failed,
        }
    }
}

/// Says the thread ended, however it did.
struct FailedOnExit(SharedState);

impl Drop for FailedOnExit {
    fn drop(&mut self) {
        self.0.set(SharedState::FAILED);
    }
}

/// A separator at work on its thread, which ends once this is dropped.
pub struct WorkerSeparator {
    state: SharedState,
    heard: Sender<AudioBlock>,
    voices: Receiver<[AudioBlock; 2]>,
}

impl fmt::Debug for WorkerSeparator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkerSeparator")
            .field("state", &self.state.get())
            .finish_non_exhaustive()
    }
}

impl WorkerSeparator {
    /// Starts the thread, which first calls `load`.
    pub fn spawn<M, L>(load: L) -> std::io::Result<Self>
    where
        M: TwoVoices,
        L: FnOnce() -> Result<M, ModelError> + Send + 'static,
    {
        let state = SharedState::new();
        let (heard, blocks) = mpsc::channel();
        let (ready, voices) = mpsc::channel();
        let shared = state.clone();
        thread::Builder::new()
            .name("anyvox-separation".to_owned())
            .spawn(move || {
                let guard = FailedOnExit(shared);
                let loading = LOADING.lock().unwrap_or_else(PoisonError::into_inner);
                if guard.0.is_abandoned() {
                    return;
                }
                let model = load();
                drop(loading);
                if let Ok(model) = model {
                    guard.0.set(SharedState::RUNNING);
                    run(BlockStream::new(model), &blocks, &ready);
                }
            })?;
        Ok(Self {
            state,
            heard,
            voices,
        })
    }
}

/// Separates until the engine lets go of the separator or the model fails.
fn run<M: TwoVoices>(
    mut stream: BlockStream<M>,
    blocks: &Receiver<AudioBlock>,
    ready: &Sender<[AudioBlock; 2]>,
) {
    for block in blocks {
        if stream.push(&block).is_err() {
            return;
        }
        while let Some(voices) = stream.take() {
            if ready.send(voices).is_err() {
                return;
            }
        }
    }
}

impl VoiceSeparator for WorkerSeparator {
    fn state(&self) -> SeparatorState {
        self.state.get()
    }

    fn delay(&self) -> Duration {
        BLOCK_DURATION * (DELAY_BLOCKS + COMPUTING_BLOCKS) as u32
    }

    fn push(&mut self, block: &AudioBlock) {
        // A thread gone is told by `state`.
        let _ = self.heard.send(*block);
    }

    fn take(&mut self, voices: &mut [AudioBlock; 2]) -> bool {
        match self.voices.try_recv() {
            Ok(next) => {
                *voices = next;
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// Gives everything to the first voice, `runs` times.
    struct Whole {
        runs: usize,
    }

    impl TwoVoices for Whole {
        fn separate(&mut self, heard: &[f32]) -> Result<[Vec<f32>; 2], ModelError> {
            self.runs = self.runs.checked_sub(1).ok_or(ModelError)?;
            Ok([heard.to_vec(), vec![0.0; heard.len()]])
        }
    }

    fn wait_for(what: impl Fn() -> bool) {
        let start = Instant::now();
        while !what() {
            assert!(start.elapsed() < Duration::from_secs(10), "too long");
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn loud() -> AudioBlock {
        AudioBlock::from_array(std::array::from_fn(
            |n| if n % 48 < 24 { 0.2 } else { -0.2 },
        ))
    }

    #[test]
    fn it_prepares_then_gives_back_every_block_within_its_delay() {
        let (go, wait) = mpsc::channel();
        let mut separator = WorkerSeparator::spawn(move || {
            wait.recv().unwrap();
            Ok(Whole { runs: 100 })
        })
        .unwrap();
        assert_eq!(separator.state(), SeparatorState::Preparing);
        go.send(()).unwrap();
        wait_for(|| separator.state() == SeparatorState::Running);
        for _ in 0..200 {
            separator.push(&loud());
        }
        let mut voices = [AudioBlock::silence(), AudioBlock::silence()];
        let start = Instant::now();
        let mut count = 0;
        while count + DELAY_BLOCKS < 200 {
            assert!(start.elapsed() < Duration::from_secs(10), "{count}");
            if separator.take(&mut voices) {
                count += 1;
            }
        }
        assert_eq!(separator.state(), SeparatorState::Running);
    }

    #[test]
    fn one_let_go_before_its_turn_loads_nothing() {
        let (go, wait) = mpsc::channel();
        let (begun, has_begun) = mpsc::channel();
        let first = WorkerSeparator::spawn(move || {
            begun.send(()).unwrap();
            wait.recv().unwrap();
            Ok(Whole { runs: 1 })
        })
        .unwrap();
        has_begun.recv().unwrap();
        let (loaded, has_loaded) = mpsc::channel();
        drop(WorkerSeparator::spawn(move || {
            loaded.send(()).unwrap();
            Ok(Whole { runs: 1 })
        }));
        go.send(()).unwrap();
        wait_for(|| first.state() == SeparatorState::Running);
        // Ends with the closure dropped, never called.
        assert!(has_loaded.recv().is_err());
    }

    #[test]
    fn a_model_that_does_not_load_or_fails_is_told() {
        let separator = WorkerSeparator::spawn(|| Err::<Whole, _>(ModelError)).unwrap();
        wait_for(|| separator.state() == SeparatorState::Failed);

        let mut separator = WorkerSeparator::spawn(|| Ok(Whole { runs: 2 })).unwrap();
        wait_for(|| separator.state() == SeparatorState::Running);
        for _ in 0..200 {
            separator.push(&loud());
        }
        wait_for(|| separator.state() == SeparatorState::Failed);
    }
}
