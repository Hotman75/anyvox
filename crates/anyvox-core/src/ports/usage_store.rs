//! Persistence port for daily and monthly usage totals.

use crate::error::ErrorCode;
use crate::metrics::usage::UsageTotals;
use crate::ports::calendar::LocalDate;

/// Saved usage totals. `today` covers `date`; `month` covers the calendar
/// month of `date`. The engine resets them when the
/// [`Calendar`](crate::ports::calendar::Calendar) reports a new day or month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageRecord {
    /// Day the totals were last updated.
    pub date: LocalDate,
    /// Totals for `date`.
    pub today: UsageTotals,
    /// Totals for the month of `date`.
    pub month: UsageTotals,
    /// Most input tokens used within a minute on `date`.
    pub peak_input_per_minute: u64,
    /// Spending alerts already given for `date` and its month.
    pub told: AlertsTold,
}

impl UsageRecord {
    /// Nothing used yet on `date` nor in its month.
    pub fn starting(date: LocalDate) -> Self {
        Self {
            date,
            today: UsageTotals::default(),
            month: UsageTotals::default(),
            peak_input_per_minute: 0,
            told: AlertsTold::default(),
        }
    }
}

/// Spending alerts already given, so each is given once per period, a
/// restart included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlertsTold {
    /// Threshold of the day.
    pub day: bool,
    /// Threshold of the month.
    pub month: bool,
}

/// Loads and saves usage totals.
pub trait UsageStore: Send + Sync {
    /// Reads saved totals; `None` on first run.
    fn load(&self) -> Result<Option<UsageRecord>, ErrorCode>;

    /// Saves totals, replacing the previous ones.
    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode>;
}
