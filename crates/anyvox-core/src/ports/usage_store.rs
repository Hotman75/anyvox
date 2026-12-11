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
}

/// Loads and saves usage totals.
pub trait UsageStore: Send + Sync {
    /// Reads saved totals; `None` on first run.
    fn load(&self) -> Result<Option<UsageRecord>, ErrorCode>;

    /// Saves totals, replacing the previous ones.
    fn save(&self, record: &UsageRecord) -> Result<(), ErrorCode>;
}
