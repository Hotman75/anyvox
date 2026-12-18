//! A model's own thread: it loads the model, then computes away from the
//! engine, which only hands over blocks and collects results.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::ports::voice_print::PrinterState;

use crate::model::ModelError;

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

    /// Whether the engine let go of the thread.
    fn is_abandoned(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }

    fn get(&self) -> PrinterState {
        match self.0.load(Ordering::Acquire) {
            Self::PREPARING => PrinterState::Preparing,
            Self::RUNNING => PrinterState::Running,
            _ => PrinterState::Failed,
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

/// A thread at work, which ends once this is dropped.
#[derive(Debug)]
pub struct ModelThread<T> {
    state: SharedState,
    heard: Sender<AudioBlock>,
    results: Receiver<T>,
}

impl<T: Send + 'static> ModelThread<T> {
    /// Starts the thread, which first calls `load`, then `run` until it
    /// returns: once the engine let go of this, or the model failed.
    pub fn spawn<M, L, R>(load: L, run: R) -> std::io::Result<Self>
    where
        L: FnOnce() -> Result<M, ModelError> + Send + 'static,
        R: FnOnce(M, &Receiver<AudioBlock>, &Sender<T>) + Send + 'static,
    {
        let state = SharedState::new();
        let (heard, blocks) = mpsc::channel();
        let (ready, results) = mpsc::channel();
        let shared = state.clone();
        thread::Builder::new()
            .name("anyvox-voices".to_owned())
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
                    run(model, &blocks, &ready);
                }
            })?;
        Ok(Self {
            state,
            heard,
            results,
        })
    }

    /// Where the thread stands.
    pub fn state(&self) -> PrinterState {
        self.state.get()
    }

    /// Hands over a block.
    pub fn push(&self, block: &AudioBlock) {
        // A thread gone is told by `state`.
        let _ = self.heard.send(*block);
    }

    /// The next result, if ready.
    pub fn take(&self) -> Option<T> {
        self.results.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Gives back how many blocks came, until it fails after `runs`.
    fn count(runs: usize, blocks: &Receiver<AudioBlock>, ready: &Sender<usize>) {
        for (index, _) in blocks.iter().take(runs).enumerate() {
            if ready.send(index).is_err() {
                return;
            }
        }
    }

    fn wait_for(what: impl Fn() -> bool) {
        let start = Instant::now();
        while !what() {
            assert!(start.elapsed() < Duration::from_secs(10), "too long");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn it_prepares_then_gives_results_in_order() {
        let (go, wait) = mpsc::channel();
        let thread = ModelThread::spawn(
            move || {
                wait.recv().unwrap();
                Ok(usize::MAX)
            },
            count,
        )
        .unwrap();
        assert_eq!(thread.state(), PrinterState::Preparing);
        go.send(()).unwrap();
        wait_for(|| thread.state() == PrinterState::Running);
        for _ in 0..3 {
            thread.push(&AudioBlock::silence());
        }
        for expected in 0..3 {
            let start = Instant::now();
            let result = loop {
                if let Some(result) = thread.take() {
                    break result;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "too long");
            };
            assert_eq!(result, expected);
        }
        assert_eq!(thread.state(), PrinterState::Running);
    }

    #[test]
    fn one_let_go_before_its_turn_loads_nothing() {
        let (go, wait) = mpsc::channel();
        let (begun, has_begun) = mpsc::channel();
        let first = ModelThread::spawn(
            move || {
                begun.send(()).unwrap();
                wait.recv().unwrap();
                Ok(1)
            },
            count,
        )
        .unwrap();
        has_begun.recv().unwrap();
        let (loaded, has_loaded) = mpsc::channel();
        drop(ModelThread::spawn(
            move || {
                loaded.send(()).unwrap();
                Ok(1)
            },
            count,
        ));
        go.send(()).unwrap();
        wait_for(|| first.state() == PrinterState::Running);
        // Ends with the closure dropped, never called.
        assert!(has_loaded.recv().is_err());
    }

    #[test]
    fn a_model_that_does_not_load_or_fails_is_told() {
        let thread = ModelThread::spawn(|| Err(ModelError), count).unwrap();
        wait_for(|| thread.state() == PrinterState::Failed);

        let thread = ModelThread::spawn(|| Ok(2), count).unwrap();
        wait_for(|| thread.state() == PrinterState::Running);
        for _ in 0..3 {
            thread.push(&AudioBlock::silence());
        }
        wait_for(|| thread.state() == PrinterState::Failed);
    }
}
