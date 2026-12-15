//! In-memory usage store, for tests and programs that keep no accounts.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::usage_store::{UsageRecord, UsageStore};

use crate::shared::Shared;

#[derive(Debug, Default)]
struct State {
    record: Option<UsageRecord>,
    saves: usize,
    failure: Option<ErrorCode>,
}

/// [`UsageStore`] keeping the totals in memory. Clones share the store.
#[derive(Clone, Debug, Default)]
pub struct MemoryUsageStore {
    shared: Shared<State>,
}

impl MemoryUsageStore {
    /// A store with nothing saved yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store holding `record`.
    pub fn with(record: UsageRecord) -> Self {
        let store = Self::new();
        store.shared.lock().record = Some(record);
        store
    }

    /// Totals saved last, if any.
    pub fn saved(&self) -> Option<UsageRecord> {
        self.shared.lock().record.clone()
    }

    /// Number of successful saves.
    pub fn saves(&self) -> usize {
        self.shared.lock().saves
    }

    /// Makes every call fail with `code` (or work again with `None`).
    pub fn set_failure(&self, code: Option<ErrorCode>) {
        self.shared.lock().failure = code;
    }
}

impl UsageStore for MemoryUsageStore {
    fn load(&self) -> Result<Option<UsageRecord>, ErrorCode> {
        let state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        Ok(state.record.clone())
    }

    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        state.record = Some(record.clone());
        state.saves += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::ports::calendar::LocalDate;

    #[test]
    fn round_trip_and_failure() {
        let store = MemoryUsageStore::new();
        assert_eq!(store.load(), Ok(None));
        let record = UsageRecord::starting(LocalDate::new(2026, 12, 15).unwrap());
        store.save(&record).unwrap();
        assert_eq!(store.load(), Ok(Some(record.clone())));
        store.set_failure(Some(ErrorCode::UsageUnavailable));
        assert_eq!(store.save(&record), Err(ErrorCode::UsageUnavailable));
        assert_eq!(store.saves(), 1);
    }
}
