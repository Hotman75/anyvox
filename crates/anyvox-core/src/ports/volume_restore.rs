//! Journal of applications' own volume while the "listen" mode lowers
//! them: the levels are saved before each lowering starts (never lowered
//! otherwise) and removed once the application is back at its own level
//! (or the user set another). Found at start, an entry means Anyvox stopped without
//! restoring (a crash), or the application had gone: the engine sets it
//! back as soon as the application plays again.

use crate::error::ErrorCode;
use crate::ports::app_audio::AppId;
use crate::ports::app_levels::AppLevels;

/// Level to set an application back to.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedVolume {
    /// Application lowered.
    pub app: AppId,
    /// Its own levels before the lowering.
    pub levels: AppLevels,
}

/// Persistent storage of the journal.
pub trait VolumeRestoreStore: Send + Sync {
    /// The saved levels (none when nothing was saved).
    fn load(&self) -> Result<Vec<SavedVolume>, ErrorCode>;

    /// Replaces the saved levels with `entries` (empty: nothing to
    /// restore).
    fn save(&self, entries: &[SavedVolume]) -> Result<(), ErrorCode>;
}

/// No journal: nothing survives the process.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoVolumeRestore;

impl VolumeRestoreStore for NoVolumeRestore {
    fn load(&self) -> Result<Vec<SavedVolume>, ErrorCode> {
        Ok(Vec::new())
    }

    fn save(&self, _entries: &[SavedVolume]) -> Result<(), ErrorCode> {
        Ok(())
    }
}
