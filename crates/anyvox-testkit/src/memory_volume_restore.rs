//! In-memory journal of applications' own volume, for tests and local
//! fakes.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::volume_restore::{SavedVolume, VolumeRestoreStore};

use crate::shared::Shared;

#[derive(Debug, Default)]
struct State {
    entries: Vec<SavedVolume>,
    failure: Option<ErrorCode>,
}

/// [`VolumeRestoreStore`] keeping the journal in memory. Clones share it,
/// so a second engine built on a clone finds what the first left.
#[derive(Clone, Debug, Default)]
pub struct MemoryVolumeRestore {
    shared: Shared<State>,
}

impl MemoryVolumeRestore {
    /// An empty journal.
    pub fn new() -> Self {
        Self::default()
    }

    /// Entries saved now.
    pub fn entries(&self) -> Vec<SavedVolume> {
        self.shared.lock().entries.clone()
    }

    /// Makes every save fail with `code` (or work again with `None`); the
    /// entries saved before stay.
    pub fn set_failure(&self, code: Option<ErrorCode>) {
        self.shared.lock().failure = code;
    }
}

impl VolumeRestoreStore for MemoryVolumeRestore {
    fn load(&self) -> Result<Vec<SavedVolume>, ErrorCode> {
        Ok(self.shared.lock().entries.clone())
    }

    fn save(&self, entries: &[SavedVolume]) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        state.entries = entries.to_vec();
        Ok(())
    }
}
