//! Format of the usage file.

use std::time::Duration;

use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::metrics::usage::{TokenUsage, UsageTotals};
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::usage_store::{AlertsTold, DayUsage, MonthUsage, RecentUsage, UsageRecord};
use serde::{Deserialize, Serialize};

/// Schema version written by this module.
const SCHEMA_VERSION: u32 = 1;

/// Usage file, version 1.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct UsageFileV1 {
    version: u32,
    /// Local date, `YYYY-MM-DD`.
    date: String,
    today: TotalsV1,
    month: TotalsV1,
    // Added after version 1 shipped: a file without them reads as no peak,
    // nothing told yet and no other day or month known.
    #[serde(default)]
    peak_input_per_minute: u64,
    #[serde(default)]
    day_alert_told: bool,
    #[serde(default)]
    month_alert_told: bool,
    #[serde(default)]
    recent_days: Vec<DayV1>,
    #[serde(default)]
    recent_months: Vec<MonthV1>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TotalsV1 {
    input_tokens: u64,
    output_tokens: u64,
    /// Audio sent, in nanoseconds (exact round trip of a `Duration`).
    sent_audio_ns: u64,
    cost_usd_micros: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct DayV1 {
    date: String,
    totals: TotalsV1,
    peak_input_per_minute: u64,
    alert_told: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct MonthV1 {
    /// A day of the month.
    date: String,
    totals: TotalsV1,
    alert_told: bool,
}

impl From<&UsageRecord> for UsageFileV1 {
    fn from(record: &UsageRecord) -> Self {
        let days = record.recent.days.iter().map(|day| DayV1 {
            date: format_date(day.date),
            totals: TotalsV1::from(&day.totals),
            peak_input_per_minute: day.peak_input_per_minute,
            alert_told: day.told,
        });
        let months = record.recent.months.iter().map(|month| MonthV1 {
            date: format_date(month.date),
            totals: TotalsV1::from(&month.totals),
            alert_told: month.told,
        });
        Self {
            version: SCHEMA_VERSION,
            date: format_date(record.date),
            today: TotalsV1::from(&record.today),
            month: TotalsV1::from(&record.month),
            peak_input_per_minute: record.peak_input_per_minute,
            day_alert_told: record.told.day,
            month_alert_told: record.told.month,
            recent_days: days.collect(),
            recent_months: months.collect(),
        }
    }
}

impl UsageFileV1 {
    /// The record, or `None` if the version is unknown or a date is wrong.
    pub(crate) fn into_record(self) -> Option<UsageRecord> {
        if self.version != SCHEMA_VERSION {
            return None;
        }
        let days = self.recent_days.into_iter().map(|day| {
            Some(DayUsage {
                date: parse_date(&day.date)?,
                totals: day.totals.into(),
                peak_input_per_minute: day.peak_input_per_minute,
                told: day.alert_told,
            })
        });
        let months = self.recent_months.into_iter().map(|month| {
            Some(MonthUsage {
                date: parse_date(&month.date)?,
                totals: month.totals.into(),
                told: month.alert_told,
            })
        });
        Some(UsageRecord {
            date: parse_date(&self.date)?,
            today: self.today.into(),
            month: self.month.into(),
            peak_input_per_minute: self.peak_input_per_minute,
            told: AlertsTold {
                day: self.day_alert_told,
                month: self.month_alert_told,
            },
            recent: RecentUsage {
                days: days.collect::<Option<_>>()?,
                months: months.collect::<Option<_>>()?,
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

/// Writes `YYYY-MM-DD`.
fn format_date(date: LocalDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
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

    #[test]
    fn parses_dates_strictly() {
        assert_eq!(parse_date("2028-02-29"), LocalDate::new(2028, 2, 29));
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2026-12"), None);
        assert_eq!(parse_date("2026-12-12-01"), None);
        assert_eq!(parse_date("today"), None);
    }

    #[test]
    fn a_wrong_date_or_version_gives_no_record() {
        let file = || {
            let date = LocalDate::new(2026, 12, 12).unwrap();
            UsageFileV1::from(&UsageRecord::starting(date))
        };
        assert!(file().into_record().is_some());
        let bad_date = UsageFileV1 {
            date: "2026-13-01".into(),
            ..file()
        };
        assert_eq!(bad_date.into_record(), None);
        let newer = UsageFileV1 {
            version: SCHEMA_VERSION + 1,
            ..file()
        };
        assert_eq!(newer.into_record(), None);
    }
}
