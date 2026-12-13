//! Journal of the listened applications' own volume for the console: in
//! memory, or the app's JSON file in a folder of the caller's choosing, so
//! a console killed while an application is lowered leaves the level to set
//! back on disk ([`recover`], `restore-volumes`).

use std::path::Path;
use std::sync::Arc;

use anyvox_core::error::ErrorCode;
use anyvox_core::listen::app_lowering::AppLowering;
use anyvox_core::listen::ducker::DuckerConfig;
use anyvox_core::ports::app_volume::AppVolume;
use anyvox_core::ports::volume_restore::VolumeRestoreStore;
use anyvox_store::{DataDir, JsonVolumeRestore};
use anyvox_testkit::memory_volume_restore::MemoryVolumeRestore;

/// Where the console keeps the journal.
#[derive(Clone)]
pub enum VolumeJournal {
    /// Lost with the process.
    Memory(MemoryVolumeRestore),
    /// `volume-restore.json` in a folder, as the app writes it.
    File(Arc<JsonVolumeRestore>),
}

impl VolumeJournal {
    /// The file journal in `dir` when given, else one in memory.
    pub fn open(dir: Option<&Path>) -> Self {
        match dir {
            Some(dir) => Self::File(Arc::new(JsonVolumeRestore::new(&DataDir::at(dir)))),
            None => Self::Memory(MemoryVolumeRestore::new()),
        }
    }

    /// The store handed to the engine.
    pub fn store(&self) -> Arc<dyn VolumeRestoreStore> {
        match self {
            Self::Memory(memory) => Arc::new(memory.clone()),
            Self::File(file) => Arc::clone(file) as Arc<dyn VolumeRestoreStore>,
        }
    }

    /// Entries saved now (levels still to set back).
    pub fn entries(&self) -> Result<usize, ErrorCode> {
        match self {
            Self::Memory(memory) => Ok(memory.entries().len()),
            Self::File(file) => file.load().map(|entries| entries.len()),
        }
    }
}

/// What [`recover`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recovered {
    /// Applications set back to their saved level.
    pub restored: usize,
    /// Entries left (applications without an audio session now).
    pub left: usize,
}

/// Sets back the levels the journal holds, as the engine does at start
/// (same code path): what a killed console left lowered.
pub fn recover(volume: &dyn AppVolume, journal: &VolumeJournal) -> Result<Recovered, ErrorCode> {
    let before = journal.entries()?;
    if before == 0 {
        return Ok(Recovered {
            restored: 0,
            left: 0,
        });
    }
    let store = journal.store();
    // The depth plays no part in recovery.
    let mut lowering = AppLowering::new(DuckerConfig::default(), 1.0);
    if let Some(code) = lowering.recover(volume, store.as_ref()) {
        return Err(code);
    }
    let left = journal.entries()?;
    Ok(Recovered {
        restored: before.saturating_sub(left),
        left,
    })
}

#[cfg(test)]
mod tests {
    use anyvox_core::ports::app_audio::AppId;
    use anyvox_core::ports::app_levels::AppLevels;
    use anyvox_core::ports::volume_restore::SavedVolume;
    use anyvox_testkit::fake_app_volume::FakeAppVolume;

    use super::*;

    #[test]
    fn sets_back_what_the_file_journal_holds() {
        let dir = std::env::temp_dir().join(format!("anyvox-cli-journal-{}", std::process::id()));
        let journal = VolumeJournal::open(Some(&dir));
        let app = AppId::new("player");
        let volume = FakeAppVolume::new();
        volume.set_level(&app, 0.25);
        journal
            .store()
            .save(&[SavedVolume {
                app: app.clone(),
                levels: AppLevels::uniform(0.9),
            }])
            .unwrap();

        let recovered = recover(&volume, &journal).unwrap();
        assert_eq!(
            recovered,
            Recovered {
                restored: 1,
                left: 0
            }
        );
        assert_eq!(journal.entries().unwrap(), 0);
        let level = volume.level(&app).unwrap();
        assert!((level - 0.9).abs() < 1e-6, "{level}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_journal_restores_nothing() {
        let journal = VolumeJournal::open(None);
        let recovered = recover(&FakeAppVolume::new(), &journal).unwrap();
        assert_eq!(
            recovered,
            Recovered {
                restored: 0,
                left: 0
            }
        );
    }
}
