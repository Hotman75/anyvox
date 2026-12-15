//! Usage totals saved on a thread of their own: the engine, which also moves
//! the audio, never waits for the disk.
//!
//! Only the latest totals matter: those still waiting when newer ones come
//! are replaced. Totals that could not be written wait for another try.
//! Dropping the store writes what is waiting, trying a few times and for a
//! few seconds at most, then returns: a write that no longer ends never keeps
//! the program from ending. Reading stays direct, without this limit.

use std::fmt;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::usage_store::{UsageRecord, UsageStore};

/// Writes tried while closing.
const CLOSING_TRIES: u32 = 3;

/// [`UsageStore`] writing to another one from its own thread.
///
/// A failed write is reported by the next [`UsageStore::save`], whose totals
/// are still written: they include those that were lost.
pub struct DeferredUsageStore {
    store: Arc<dyn UsageStore>,
    shared: Arc<Shared>,
    /// `None` when the thread could not start: saves are then direct.
    writer: Option<Writer>,
    /// Longest time spent closing.
    closing_limit: Duration,
}

/// The thread that writes.
struct Writer {
    thread: JoinHandle<()>,
    /// Disconnected once the thread ends, even by a panic. Locked only so
    /// that the store can be shared between threads.
    ended: Mutex<Receiver<()>>,
}

impl fmt::Debug for DeferredUsageStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeferredUsageStore")
            .field("deferred", &self.writer.is_some())
            .finish_non_exhaustive()
    }
}

/// How long things take.
#[derive(Clone, Copy, Debug)]
struct Delays {
    /// Left after a failed write before the next try.
    running: Duration,
    /// Same while closing. Short: the program is waiting to end.
    closing: Duration,
    /// Longest time spent closing, a write that hangs included.
    closing_limit: Duration,
}

impl Default for Delays {
    fn default() -> Self {
        Self {
            running: Duration::from_secs(5),
            closing: Duration::from_millis(100),
            closing_limit: Duration::from_secs(3),
        }
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

#[derive(Default)]
struct State {
    waiting: Option<UsageRecord>,
    /// When to try again what could not be written; new totals do not wait.
    retry_at: Option<Instant>,
    failed: Option<ErrorCode>,
    closing: bool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // Plain values, valid whatever panicked while holding the lock.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl DeferredUsageStore {
    /// Saves to `store`.
    pub fn new(store: Arc<dyn UsageStore>) -> Self {
        Self::with_delays(store, Delays::default())
    }

    fn with_delays(store: Arc<dyn UsageStore>, delays: Delays) -> Self {
        let shared = Arc::new(Shared::default());
        let (running, ended) = channel();
        let writer = std::thread::Builder::new()
            .name("anyvox-usage".into())
            .spawn({
                let (store, shared) = (Arc::clone(&store), Arc::clone(&shared));
                move || {
                    // Dropped when the thread ends, which closing waits for.
                    let _running: Sender<()> = running;
                    write_all(store.as_ref(), &shared, delays);
                }
            })
            .ok()
            .map(|thread| Writer {
                thread,
                ended: Mutex::new(ended),
            });
        Self {
            store,
            shared,
            writer,
            closing_limit: delays.closing_limit,
        }
    }
}

impl UsageStore for DeferredUsageStore {
    fn load(&self) -> Result<Option<UsageRecord>, ErrorCode> {
        self.store.load()
    }

    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode> {
        if self.writer.is_none() {
            return self.store.save(record);
        }
        let mut state = self.shared.lock();
        state.waiting = Some(record.clone());
        state.retry_at = None;
        self.shared.wake.notify_one();
        state.failed.take().map_or(Ok(()), Err)
    }
}

impl Drop for DeferredUsageStore {
    fn drop(&mut self) {
        {
            let mut state = self.shared.lock();
            state.closing = true;
            state.retry_at = None;
        }
        self.shared.wake.notify_one();
        let Some(writer) = self.writer.take() else {
            return;
        };
        let ended = writer
            .ended
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        // Past the limit the thread is left to itself: it ends with its
        // write, or with the program.
        if ended.recv_timeout(self.closing_limit) != Err(RecvTimeoutError::Timeout) {
            let _ = writer.thread.join();
        }
    }
}

/// Writes what is waiting until the store closes with nothing left, or with
/// totals that cannot be written.
fn write_all(store: &dyn UsageStore, shared: &Shared, delays: Delays) {
    let mut closing_tries = 0;
    let mut state = shared.lock();
    loop {
        let delay = state
            .retry_at
            .map(|at| at.saturating_duration_since(Instant::now()))
            .filter(|delay| !delay.is_zero());
        if state.waiting.is_none() {
            if state.closing {
                return;
            }
            state = shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        } else if let Some(delay) = delay {
            state = shared
                .wake
                .wait_timeout(state, delay)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        } else if let Some(record) = state.waiting.take() {
            let closing = state.closing;
            state.retry_at = None;
            drop(state);
            let result = store.save(&record);
            state = shared.lock();
            state.failed = result.err();
            if state.failed.is_none() {
                continue;
            }
            if closing {
                closing_tries += 1;
                if closing_tries >= CLOSING_TRIES {
                    return;
                }
            }
            // Newer totals include these, and are written at once; so is
            // what is left when the store started closing meanwhile.
            if state.waiting.is_none() {
                state.waiting = Some(record);
                if closing {
                    state.retry_at = Some(Instant::now() + delays.closing);
                } else if !state.closing {
                    state.retry_at = Some(Instant::now() + delays.running);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::ports::calendar::LocalDate;

    const FAILURE: Result<(), ErrorCode> = Err(ErrorCode::UsageUnavailable);

    /// Retries at once, or never within a test.
    const AT_ONCE: Duration = Duration::from_millis(1);
    const NEVER: Duration = Duration::from_secs(3_600);

    /// Announces each write, then waits for its result.
    struct GatedStore {
        started: Mutex<Sender<UsageRecord>>,
        results: Mutex<Receiver<Result<(), ErrorCode>>>,
    }

    impl UsageStore for GatedStore {
        fn load(&self) -> Result<Option<UsageRecord>, ErrorCode> {
            Ok(Some(record(9)))
        }

        fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode> {
            self.started.lock().unwrap().send(record.clone()).unwrap();
            self.results.lock().unwrap().recv().unwrap()
        }
    }

    fn record(peak: u64) -> UsageRecord {
        UsageRecord {
            peak_input_per_minute: peak,
            ..UsageRecord::starting(LocalDate::new(2026, 12, 15).unwrap())
        }
    }

    fn gated(
        running: Duration,
    ) -> (
        DeferredUsageStore,
        Receiver<UsageRecord>,
        Sender<Result<(), ErrorCode>>,
    ) {
        gated_closing_within(Duration::from_secs(60), running)
    }

    fn gated_closing_within(
        closing_limit: Duration,
        running: Duration,
    ) -> (
        DeferredUsageStore,
        Receiver<UsageRecord>,
        Sender<Result<(), ErrorCode>>,
    ) {
        let (started, starts) = channel();
        let (send_result, results) = channel();
        let store = GatedStore {
            started: Mutex::new(started),
            results: Mutex::new(results),
        };
        let delays = Delays {
            running,
            closing: AT_ONCE,
            closing_limit,
        };
        let store = DeferredUsageStore::with_delays(Arc::new(store), delays);
        (store, starts, send_result)
    }

    fn next(starts: &Receiver<UsageRecord>) -> UsageRecord {
        starts.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    fn wait_failed(store: &DeferredUsageStore) {
        let failed = (0..1_000).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            store.shared.lock().failed.is_some()
        });
        assert!(failed);
    }

    #[test]
    fn saving_does_not_wait_and_closing_writes_the_latest() {
        let (store, starts, results) = gated(NEVER);
        assert_eq!(store.load(), Ok(Some(record(9))));
        assert_eq!(store.save(&record(1)), Ok(()));
        assert_eq!(next(&starts), record(1));
        // The first write is stuck; the second is replaced by the third.
        assert_eq!(store.save(&record(2)), Ok(()));
        assert_eq!(store.save(&record(3)), Ok(()));
        results.send(Ok(())).unwrap();
        results.send(Ok(())).unwrap();
        drop(store);
        assert_eq!(starts.try_iter().collect::<Vec<_>>(), vec![record(3)]);
    }

    #[test]
    fn a_failed_write_is_reported_by_the_next_save() {
        let (store, starts, results) = gated(NEVER);
        assert_eq!(store.save(&record(1)), Ok(()));
        next(&starts);
        results.send(FAILURE).unwrap();
        // The writer takes the lock back after the failure: until then the
        // save that follows sees nothing yet.
        results.send(Ok(())).unwrap();
        wait_failed(&store);
        assert_eq!(store.save(&record(2)), FAILURE, "told once");
        assert_eq!(next(&starts), record(2), "still written, without delay");
    }

    #[test]
    fn a_failed_write_is_tried_again_by_itself() {
        let (store, starts, results) = gated(AT_ONCE);
        assert_eq!(store.save(&record(1)), Ok(()));
        for result in [FAILURE, FAILURE, Ok(())] {
            assert_eq!(next(&starts), record(1));
            results.send(result).unwrap();
        }
        drop(store);
        assert_eq!(starts.try_iter().count(), 0, "written once");
    }

    #[test]
    fn a_failed_write_gives_way_to_newer_totals() {
        let (store, starts, results) = gated(NEVER);
        assert_eq!(store.save(&record(1)), Ok(()));
        next(&starts);
        assert_eq!(store.save(&record(2)), Ok(()));
        results.send(FAILURE).unwrap();
        assert_eq!(next(&starts), record(2));
        results.send(Ok(())).unwrap();
        drop(store);
        assert_eq!(starts.try_iter().count(), 0);
    }

    #[test]
    fn closing_does_not_wait_for_a_write_that_hangs() {
        let (store, starts, results) = gated_closing_within(Duration::from_millis(50), NEVER);
        assert_eq!(store.save(&record(1)), Ok(()));
        next(&starts);
        // The write gets no answer while the store is dropped.
        let (send_closed, closed) = channel();
        std::thread::spawn(move || {
            drop(store);
            let _ = send_closed.send(());
        });
        assert_eq!(closed.recv_timeout(Duration::from_secs(10)), Ok(()));
        // Lets the thread end.
        results.send(Ok(())).unwrap();
    }

    #[test]
    fn closing_tries_again_then_gives_up() {
        for (results_given, tries) in [(vec![FAILURE, Ok(())], 2), (vec![FAILURE; 9], 3)] {
            let (store, starts, results) = gated(NEVER);
            assert_eq!(store.save(&record(1)), Ok(()));
            next(&starts);
            results.send(FAILURE).unwrap();
            wait_failed(&store);
            for result in results_given {
                results.send(result).unwrap();
            }
            drop(store);
            let written: Vec<_> = starts.try_iter().collect();
            assert_eq!(written, vec![record(1); tries]);
        }
    }
}
