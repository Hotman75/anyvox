//! Persistence port for daily and monthly usage totals.

use crate::error::ErrorCode;
use crate::metrics::usage::UsageTotals;
use crate::ports::calendar::LocalDate;

/// Saved usage totals. `today` covers `date`; `month` covers the calendar
/// month of `date`. The engine moves them to another day or month when the
/// [`Calendar`](crate::ports::calendar::Calendar) reports one.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// Other days and months used lately, found again if the date comes back
    /// to them (a clock set wrong, then right).
    pub recent: RecentUsage,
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
            recent: RecentUsage::default(),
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

/// A day other than the record's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayUsage {
    /// The day.
    pub date: LocalDate,
    /// Its totals.
    pub totals: UsageTotals,
    /// Most input tokens used within a minute.
    pub peak_input_per_minute: u64,
    /// Whether the alert of the day was given.
    pub told: bool,
}

/// A month other than the record's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthUsage {
    /// A day of the month.
    pub date: LocalDate,
    /// Its totals.
    pub totals: UsageTotals,
    /// Whether the alert of the month was given.
    pub told: bool,
}

/// The days and months left last, the latest at the end. A bounded list,
/// without those in which nothing was used.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentUsage {
    /// Days.
    pub days: Vec<DayUsage>,
    /// Months.
    pub months: Vec<MonthUsage>,
}

/// Loads and saves usage totals.
///
/// Totals that could not be read must not be replaced: until
/// [`UsageStore::load`] answers `Ok` or [`ErrorCode::UsageInvalid`], the
/// caller saves nothing and asks again.
pub trait UsageStore: Send + Sync {
    /// Reads saved totals; `None` on first run.
    ///
    /// [`ErrorCode::UsageInvalid`] when they made no sense and were put
    /// aside: there is nothing left to read. Any other error may pass.
    fn load(&self) -> Result<Option<UsageRecord>, ErrorCode>;

    /// Saves totals, replacing the previous ones.
    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode>;
}
