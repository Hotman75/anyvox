//! Usage and cost figures.

use anyvox_core::metrics::budget::SpendingPeriod;
use anyvox_core::metrics::usage::{UsageSnapshot, UsageTotals};
use serde::Serialize;

use crate::dto::millis;

/// Totals over one period.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotalsDto {
    /// Input tokens counted by the service.
    pub input_tokens: u64,
    /// Output tokens counted by the service.
    pub output_tokens: u64,
    /// Audio sent, in milliseconds.
    pub sent_audio_ms: u64,
    /// Estimated cost, in micro-dollars.
    pub cost_usd_micros: u64,
}

impl From<UsageTotals> for UsageTotalsDto {
    fn from(totals: UsageTotals) -> Self {
        Self {
            input_tokens: totals.tokens.input_tokens,
            output_tokens: totals.tokens.output_tokens,
            sent_audio_ms: millis(totals.sent_audio),
            cost_usd_micros: totals.cost.0,
        }
    }
}

/// Period a spending threshold covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SpendingPeriodDto {
    /// The local day.
    Day,
    /// The calendar month.
    Month,
}

impl From<SpendingPeriod> for SpendingPeriodDto {
    fn from(period: SpendingPeriod) -> Self {
        match period {
            SpendingPeriod::Day => Self::Day,
            SpendingPeriod::Month => Self::Month,
        }
    }
}

/// Usage of the current session, today and this month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDto {
    /// Since translation was switched on.
    pub session: UsageTotalsDto,
    /// Today.
    pub today: UsageTotalsDto,
    /// This month.
    pub month: UsageTotalsDto,
    /// Most input tokens used within a minute today.
    pub peak_input_per_minute: u64,
}

impl From<UsageSnapshot> for UsageDto {
    fn from(usage: UsageSnapshot) -> Self {
        Self {
            session: usage.session.into(),
            today: usage.today.into(),
            month: usage.month.into(),
            peak_input_per_minute: usage.peak_input_per_minute,
        }
    }
}
