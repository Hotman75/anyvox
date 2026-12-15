//! Daily and monthly usage totals saved as a versioned JSON file.

use std::path::PathBuf;
use std::sync::Mutex;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::usage_store::{UsageRecord, UsageStore};

use crate::json_file::{self, JsonFileError};
use crate::paths::DataDir;
use crate::set_aside::set_aside;
use crate::usage_schema::UsageFileV1;

/// [`UsageStore`] backed by `usage.json`.
///
/// A file that cannot be read for now is reported as
/// [`ErrorCode::UsageUnavailable`]. One that makes no sense (not the
/// expected JSON, unknown version) is put aside as `usage.json.bad` and
/// reported as [`ErrorCode::UsageInvalid`]; while it cannot be put aside, it
/// counts as unreadable, so that nothing is written over it.
#[derive(Debug)]
pub struct JsonUsageStore {
    path: PathBuf,
    /// Serialises saves from several threads.
    write_lock: Mutex<()>,
}

impl JsonUsageStore {
    /// Store using the usage file of `dir`.
    pub fn new(dir: &DataDir) -> Self {
        Self {
            path: dir.usage_path(),
            write_lock: Mutex::new(()),
        }
    }
}

impl UsageStore for JsonUsageStore {
    fn load(&self) -> Result<Option<UsageRecord>, ErrorCode> {
        let record = match json_file::read::<UsageFileV1>(&self.path) {
            Ok(None) => return Ok(None),
            Ok(Some(file)) => file.into_record(),
            Err(JsonFileError::Malformed) => None,
            Err(JsonFileError::Io) => return Err(ErrorCode::UsageUnavailable),
        };
        if record.is_none() {
            set_aside(&self.path).map_err(|_| ErrorCode::UsageUnavailable)?;
            return Err(ErrorCode::UsageInvalid);
        }
        Ok(record)
    }

    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| ErrorCode::UsageUnavailable)?;
        json_file::write_atomic(&self.path, &UsageFileV1::from(record))
            .map_err(|_| ErrorCode::UsageUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::metrics::cost::UsdMicros;
    use anyvox_core::metrics::usage::{TokenUsage, UsageTotals};
    use anyvox_core::ports::calendar::LocalDate;
    use anyvox_core::ports::usage_store::{AlertsTold, DayUsage, MonthUsage, RecentUsage};
    use std::time::Duration;

    fn scratch(name: &str) -> DataDir {
        let root =
            std::env::temp_dir().join(format!("anyvox-store-usage-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        DataDir::at(root)
    }

    fn record() -> UsageRecord {
        let totals = |n: u64| UsageTotals {
            tokens: TokenUsage {
                input_tokens: 25 * n,
                output_tokens: 25 * n,
            },
            sent_audio: Duration::from_millis(1_000 * n + 7),
            cost: UsdMicros(613 * n),
        };
        UsageRecord {
            date: LocalDate::new(2026, 12, 12).unwrap(),
            today: totals(60),
            month: totals(3_600),
            peak_input_per_minute: 1_500,
            told: AlertsTold {
                day: true,
                month: false,
            },
            recent: RecentUsage {
                days: vec![DayUsage {
                    date: LocalDate::new(2026, 12, 11).unwrap(),
                    totals: totals(30),
                    peak_input_per_minute: 900,
                    told: true,
                }],
                months: vec![MonthUsage {
                    date: LocalDate::new(2026, 11, 30).unwrap(),
                    totals: totals(7_200),
                    told: true,
                }],
            },
        }
    }

    #[test]
    fn first_run_has_no_record() {
        assert_eq!(JsonUsageStore::new(&scratch("first-run")).load(), Ok(None));
    }

    #[test]
    fn round_trips() {
        let dir = scratch("round-trip");
        JsonUsageStore::new(&dir).save(&record()).unwrap();
        assert_eq!(JsonUsageStore::new(&dir).load(), Ok(Some(record())));
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_file_written_before_the_later_fields_is_read() {
        let dir = scratch("older");
        let mut file = serde_json::to_value(UsageFileV1::from(&record())).unwrap();
        for added in [
            "peak_input_per_minute",
            "day_alert_told",
            "month_alert_told",
            "recent_days",
            "recent_months",
        ] {
            file.as_object_mut().unwrap().remove(added).unwrap();
        }
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(dir.usage_path(), serde_json::to_vec(&file).unwrap()).unwrap();
        let expected = UsageRecord {
            peak_input_per_minute: 0,
            told: AlertsTold::default(),
            recent: RecentUsage::default(),
            ..record()
        };
        assert_eq!(JsonUsageStore::new(&dir).load(), Ok(Some(expected)));
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_file_that_makes_no_sense_is_put_aside() {
        let dir = scratch("invalid");
        std::fs::create_dir_all(dir.root()).unwrap();
        let mut newer = serde_json::to_value(UsageFileV1::from(&record())).unwrap();
        newer["version"] = 2.into();
        let newer = serde_json::to_vec(&newer).unwrap();
        let store = JsonUsageStore::new(&dir);
        for (content, aside) in [
            (b"{ not json".as_slice(), "usage.json.bad"),
            (newer.as_slice(), "usage.json.bad.2"),
        ] {
            std::fs::write(dir.usage_path(), content).unwrap();
            assert_eq!(store.load(), Err(ErrorCode::UsageInvalid));
            assert_eq!(std::fs::read(dir.root().join(aside)).unwrap(), content);
            assert_eq!(store.load(), Ok(None), "nothing left to read");
        }
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    /// Opens `path` sharing it with nobody, as a backup tool may.
    #[cfg(windows)]
    fn lock(path: &std::path::Path, share: u32) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(path)
            .unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_is_unavailable_then_read() {
        let dir = scratch("locked");
        let store = JsonUsageStore::new(&dir);
        store.save(&record()).unwrap();
        let locked = lock(&dir.usage_path(), 0);
        assert_eq!(store.load(), Err(ErrorCode::UsageUnavailable));
        drop(locked);
        assert_eq!(store.load(), Ok(Some(record())));
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn an_invalid_file_that_cannot_be_moved_counts_as_unreadable() {
        /// Others may read, not rename (`FILE_SHARE_READ`).
        const SHARE_READ: u32 = 1;
        let dir = scratch("invalid-locked");
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(dir.usage_path(), b"{ not json").unwrap();
        let store = JsonUsageStore::new(&dir);
        let locked = lock(&dir.usage_path(), SHARE_READ);
        assert_eq!(store.load(), Err(ErrorCode::UsageUnavailable));
        drop(locked);
        assert_eq!(store.load(), Err(ErrorCode::UsageInvalid));
        std::fs::remove_dir_all(dir.root()).unwrap();
    }
}
