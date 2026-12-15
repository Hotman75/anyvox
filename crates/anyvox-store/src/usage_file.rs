//! Daily and monthly usage totals saved as a versioned JSON file.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::metrics::usage::{TokenUsage, UsageTotals};
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::usage_store::{AlertsTold, UsageRecord, UsageStore};
use serde::{Deserialize, Serialize};

use crate::json_file;
use crate::paths::DataDir;

/// Schema version written by this module.
const SCHEMA_VERSION: u32 = 1;

/// [`UsageStore`] backed by `usage.json`.
///
/// An unreadable file is reported as [`ErrorCode::SettingsUnavailable`]; the
/// engine decides whether to start from zero.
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
        let file = json_file::read::<UsageFileV1>(&self.path)
            .map_err(|_| ErrorCode::SettingsUnavailable)?;
        file.map(UsageFileV1::into_record).transpose()
    }

    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| ErrorCode::SettingsUnavailable)?;
        json_file::write_atomic(&self.path, &UsageFileV1::from(record))
            .map_err(|_| ErrorCode::SettingsUnavailable)
    }
}

/// Usage file, version 1.
#[derive(Debug, Serialize, Deserialize)]
struct UsageFileV1 {
    version: u32,
    /// Local date, `YYYY-MM-DD`.
    date: String,
    today: TotalsV1,
    month: TotalsV1,
    // Added after version 1 shipped: a file without them reads as no peak
    // and nothing told yet.
    #[serde(default)]
    peak_input_per_minute: u64,
    #[serde(default)]
    day_alert_told: bool,
    #[serde(default)]
    month_alert_told: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct TotalsV1 {
    input_tokens: u64,
    output_tokens: u64,
    /// Audio sent, in nanoseconds (exact round trip of a `Duration`).
    sent_audio_ns: u64,
    cost_usd_micros: u64,
}

impl From<&UsageRecord> for UsageFileV1 {
    fn from(record: &UsageRecord) -> Self {
        let d = record.date;
        Self {
            version: SCHEMA_VERSION,
            date: format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()),
            today: TotalsV1::from(&record.today),
            month: TotalsV1::from(&record.month),
            peak_input_per_minute: record.peak_input_per_minute,
            day_alert_told: record.told.day,
            month_alert_told: record.told.month,
        }
    }
}

impl UsageFileV1 {
    fn into_record(self) -> Result<UsageRecord, ErrorCode> {
        if self.version != SCHEMA_VERSION {
            return Err(ErrorCode::SettingsUnavailable);
        }
        Ok(UsageRecord {
            date: parse_date(&self.date).ok_or(ErrorCode::SettingsUnavailable)?,
            today: self.today.into(),
            month: self.month.into(),
            peak_input_per_minute: self.peak_input_per_minute,
            told: AlertsTold {
                day: self.day_alert_told,
                month: self.month_alert_told,
            },
        })
    }
}

impl From<&UsageTotals> for TotalsV1 {
    fn from(t: &UsageTotals) -> Self {
        Self {
            input_tokens: t.tokens.input_tokens,
            output_tokens: t.tokens.output_tokens,
            sent_audio_ns: u64::try_from(t.sent_audio.as_nanos()).unwrap_or(u64::MAX),
            cost_usd_micros: t.cost.0,
        }
    }
}

impl From<TotalsV1> for UsageTotals {
    fn from(t: TotalsV1) -> Self {
        Self {
            tokens: TokenUsage {
                input_tokens: t.input_tokens,
                output_tokens: t.output_tokens,
            },
            sent_audio: Duration::from_nanos(t.sent_audio_ns),
            cost: UsdMicros(t.cost_usd_micros),
        }
    }
}

/// Parses `YYYY-MM-DD`.
fn parse_date(text: &str) -> Option<LocalDate> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    LocalDate::new(year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_file_written_before_the_peak_and_the_alerts_is_read() {
        let dir = scratch("older");
        let mut file = serde_json::to_value(UsageFileV1::from(&record())).unwrap();
        for added in [
            "peak_input_per_minute",
            "day_alert_told",
            "month_alert_told",
        ] {
            file.as_object_mut().unwrap().remove(added).unwrap();
        }
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(dir.usage_path(), serde_json::to_vec(&file).unwrap()).unwrap();
        let expected = UsageRecord {
            peak_input_per_minute: 0,
            told: AlertsTold::default(),
            ..record()
        };
        assert_eq!(JsonUsageStore::new(&dir).load(), Ok(Some(expected)));
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn parses_dates_strictly() {
        assert_eq!(parse_date("2028-02-29"), LocalDate::new(2028, 2, 29));
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2026-12"), None);
        assert_eq!(parse_date("2026-12-12-01"), None);
        assert_eq!(parse_date("today"), None);
    }

    #[test]
    fn bad_date_is_an_error() {
        let dir = scratch("bad-date");
        std::fs::create_dir_all(dir.root()).unwrap();
        let mut file = UsageFileV1::from(&record());
        file.date = "2026-13-01".into();
        std::fs::write(dir.usage_path(), serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(
            JsonUsageStore::new(&dir).load(),
            Err(ErrorCode::SettingsUnavailable)
        );
        std::fs::remove_dir_all(dir.root()).unwrap();
    }
}
