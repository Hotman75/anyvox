//! Journal of applications' own volume while the "listen" mode lowers
//! them, saved as a versioned JSON file so a crash never leaves an
//! application lowered (see
//! [`VolumeRestoreStore`](anyvox_core::ports::volume_restore::VolumeRestoreStore)).
//! Holds application and session identifiers and levels only.
//!
//! Read tolerantly: an entry that cannot be read is skipped, the others are
//! kept. A file that cannot be read at all (not JSON, another version) is
//! set aside next to the journal before anything is written over it.

use std::path::PathBuf;
use std::sync::Mutex;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_levels::{AppLevels, SessionLevel};
use anyvox_core::ports::volume_restore::{SavedVolume, VolumeRestoreStore};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json_file::{self, JsonFileError};
use crate::paths::DataDir;

/// Schema version written by this module.
const SCHEMA_VERSION: u32 = 1;

/// [`VolumeRestoreStore`] backed by `volume-restore.json`.
#[derive(Debug)]
pub struct JsonVolumeRestore {
    path: PathBuf,
    /// Serialises saves from several threads.
    write_lock: Mutex<()>,
}

impl JsonVolumeRestore {
    /// Store using the journal file of `dir`.
    pub fn new(dir: &DataDir) -> Self {
        Self {
            path: dir.volume_restore_path(),
            write_lock: Mutex::new(()),
        }
    }

    /// Where an unreadable journal is set aside.
    fn set_aside_path(&self) -> PathBuf {
        self.path.with_extension("unreadable.json")
    }

    /// Moves the unreadable journal aside, so the next save does not
    /// destroy it.
    fn set_aside(&self) {
        let _ = std::fs::rename(&self.path, self.set_aside_path());
    }
}

impl VolumeRestoreStore for JsonVolumeRestore {
    fn load(&self) -> Result<Vec<SavedVolume>, ErrorCode> {
        let file = match json_file::read::<Value>(&self.path) {
            Ok(Some(file)) => file,
            Ok(None) => return Ok(Vec::new()),
            Err(JsonFileError::Malformed) => {
                self.set_aside();
                return Err(ErrorCode::VolumeJournalUnavailable);
            }
            Err(JsonFileError::Io) => return Err(ErrorCode::VolumeJournalUnavailable),
        };
        match entries_of(&file) {
            Some(entries) => Ok(entries),
            None => {
                self.set_aside();
                Err(ErrorCode::VolumeJournalUnavailable)
            }
        }
    }

    fn save(&self, entries: &[SavedVolume]) -> Result<(), ErrorCode> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| ErrorCode::VolumeJournalUnavailable)?;
        let file = JournalV1 {
            version: SCHEMA_VERSION,
            entries: entries.iter().map(EntryV1::from).collect(),
        };
        json_file::write_atomic(&self.path, &file).map_err(|_| ErrorCode::VolumeJournalUnavailable)
    }
}

/// The readable entries of a version 1 journal; `None` if `file` is not
/// one.
fn entries_of(file: &Value) -> Option<Vec<SavedVolume>> {
    let version = file.get("version")?.as_u64()?;
    if version != u64::from(SCHEMA_VERSION) {
        return None;
    }
    let entries = file.get("entries")?.as_array()?;
    Some(
        entries
            .iter()
            .filter_map(|entry| serde_json::from_value::<EntryV1>(entry.clone()).ok())
            .filter_map(EntryV1::into_saved)
            .collect(),
    )
}

/// Journal file, version 1.
#[derive(Debug, Serialize, Deserialize)]
struct JournalV1 {
    version: u32,
    entries: Vec<EntryV1>,
}

#[derive(Debug, Serialize, Deserialize)]
struct EntryV1 {
    app: String,
    /// Level of the sessions not listed.
    level: f32,
    /// Level of each session (absent from journals written before).
    #[serde(default)]
    sessions: Vec<SessionV1>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SessionV1 {
    id: String,
    level: f32,
}

impl From<&SavedVolume> for EntryV1 {
    fn from(entry: &SavedVolume) -> Self {
        Self {
            app: entry.app.as_str().to_owned(),
            level: entry.levels.fallback,
            sessions: entry
                .levels
                .sessions
                .iter()
                .map(|s| SessionV1 {
                    id: s.session.clone(),
                    level: s.level,
                })
                .collect(),
        }
    }
}

impl EntryV1 {
    /// The entry, if its levels are numbers; sessions without one are
    /// dropped.
    fn into_saved(self) -> Option<SavedVolume> {
        if !self.level.is_finite() || self.app.is_empty() {
            return None;
        }
        Some(SavedVolume {
            app: AppId::new(self.app),
            levels: AppLevels {
                fallback: self.level.clamp(0.0, 1.0),
                sessions: self
                    .sessions
                    .into_iter()
                    .filter(|s| s.level.is_finite())
                    .map(|s| SessionLevel {
                        session: s.id,
                        level: s.level.clamp(0.0, 1.0),
                    })
                    .collect(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> DataDir {
        let root =
            std::env::temp_dir().join(format!("anyvox-store-volume-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        DataDir::at(root)
    }

    #[test]
    fn first_run_has_nothing_to_restore() {
        let store = JsonVolumeRestore::new(&scratch("first-run"));
        assert_eq!(store.load(), Ok(Vec::new()));
    }

    #[test]
    fn round_trips_and_clears() {
        let dir = scratch("round-trip");
        let entries = vec![SavedVolume {
            app: AppId::new(r"c:\apps\player.exe"),
            levels: AppLevels {
                fallback: 0.75,
                sessions: vec![SessionLevel {
                    session: "s1".to_owned(),
                    level: 0.5,
                }],
            },
        }];
        JsonVolumeRestore::new(&dir).save(&entries).unwrap();
        assert_eq!(JsonVolumeRestore::new(&dir).load(), Ok(entries));
        JsonVolumeRestore::new(&dir).save(&[]).unwrap();
        assert_eq!(JsonVolumeRestore::new(&dir).load(), Ok(Vec::new()));
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn another_version_is_set_aside() {
        let dir = scratch("version");
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(dir.volume_restore_path(), br#"{"version":9,"entries":[]}"#).unwrap();
        let store = JsonVolumeRestore::new(&dir);
        assert_eq!(store.load(), Err(ErrorCode::VolumeJournalUnavailable));
        assert!(store.set_aside_path().exists(), "kept aside");
        assert!(!dir.volume_restore_path().exists());
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn an_unreadable_file_is_set_aside_before_any_save() {
        let dir = scratch("garbage");
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(dir.volume_restore_path(), b"not json").unwrap();
        let store = JsonVolumeRestore::new(&dir);
        assert_eq!(store.load(), Err(ErrorCode::VolumeJournalUnavailable));
        store.save(&[]).unwrap();
        assert_eq!(
            std::fs::read(store.set_aside_path()).unwrap(),
            b"not json",
            "never written over"
        );
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_bad_entry_does_not_lose_the_others() {
        let dir = scratch("entries");
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(
            dir.volume_restore_path(),
            br#"{"version":1,"entries":[{"app":"a","level":"loud"},{"app":"b","level":0.5}]}"#,
        )
        .unwrap();
        let entries = JsonVolumeRestore::new(&dir).load().unwrap();
        assert_eq!(
            entries,
            [SavedVolume {
                app: AppId::new("b"),
                levels: AppLevels::uniform(0.5),
            }]
        );
        std::fs::remove_dir_all(dir.root()).unwrap();
    }
}
