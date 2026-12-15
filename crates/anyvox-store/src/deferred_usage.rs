//! Usage totals saved on a thread of their own: the engine, which also moves
//! the audio, never waits for the disk.
//!
//! Only the latest totals matter: those still waiting when newer ones come
//! are replaced. Dropping the store writes what is waiting, then returns.

use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::usage_store::{UsageRecord, UsageStore};

/// [`UsageStore`] writing to another one from its own thread.
///
/// A failed write is reported by the next [`UsageStore::save`], whose totals
/// are still written: they include those that were lost.
pub struct DeferredUsageStore {
    store: Arc<dyn UsageStore>,
    shared: Arc<Shared>,
    /// `None` when the thread could not start: saves are then direct.
    writer: Option<JoinHandle<()>>,
}

impl fmt::Debug for DeferredUsageStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeferredUsageStore")
            .field("deferred", &self.writer.is_some())
            .finish_non_exhaustive()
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
        let shared = Arc::new(Shared::default());
        let writer = std::thread::Builder::new()
            .name("anyvox-usage".into())
            .spawn({
                let (store, shared) = (Arc::clone(&store), Arc::clone(&shared));
                move || write_all(store.as_ref(), &shared)
            })
            .ok();
        Self {
            store,
            shared,
            writer,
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
        state.waiting = Some(*record);
        self.shared.wake.notify_one();
        state.failed.take().map_or(Ok(()), Err)
    }
}

impl Drop for DeferredUsageStore {
    fn drop(&mut self) {
        self.shared.lock().closing = true;
        self.shared.wake.notify_one();
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// Writes what is waiting until the store closes with nothing left.
fn write_all(store: &dyn UsageStore, shared: &Shared) {
    let mut state = shared.lock();
    loop {
        if let Some(record) = state.waiting.take() {
            drop(state);
            let result = store.save(&record);
            state = shared.lock();
            state.failed = result.err();
        } else if state.closing {
            return;
        } else {
            state = shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::ports::calendar::LocalDate;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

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
            self.started.lock().unwrap().send(*record).unwrap();
            self.results.lock().unwrap().recv().unwrap()
        }
    }

    fn record(peak: u64) -> UsageRecord {
        UsageRecord {
            peak_input_per_minute: peak,
            ..UsageRecord::starting(LocalDate::new(2026, 12, 15).unwrap())
        }
    }

    fn gated() -> (
        DeferredUsageStore,
        Receiver<UsageRecord>,
        Sender<Result<(), ErrorCode>>,
    ) {
        let (started, starts) = channel();
        let (send_result, results) = channel();
        let store = DeferredUsageStore::new(Arc::new(GatedStore {
            started: Mutex::new(started),
            results: Mutex::new(results),
        }));
        (store, starts, send_result)
    }

    fn next(starts: &Receiver<UsageRecord>) -> UsageRecord {
        starts.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    #[test]
    fn saving_does_not_wait_and_closing_writes_the_latest() {
        let (store, starts, results) = gated();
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
        let (store, starts, results) = gated();
        assert_eq!(store.save(&record(1)), Ok(()));
        next(&starts);
        results.send(Err(ErrorCode::SettingsUnavailable)).unwrap();
        // The writer takes the lock back after the failure: until then the
        // save that follows sees nothing yet.
        results.send(Ok(())).unwrap();
        let reported = (0..1_000).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            store.shared.lock().failed == Some(ErrorCode::SettingsUnavailable)
        });
        assert!(reported);
        assert_eq!(
            store.save(&record(2)),
            Err(ErrorCode::SettingsUnavailable),
            "told once"
        );
        assert_eq!(next(&starts), record(2), "still written");
    }
}
