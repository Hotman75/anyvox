//! Accounts of the session, the day and the month: adds what both
//! directions used, prices it when the key is paid, and starts a day or a
//! month afresh when the date changes.

use crate::config::pricing::PriceList;
use crate::metrics::cost::UsdMicros;
use crate::metrics::cost_meter::CostMeter;
use crate::metrics::minute_peak::MinuteWindow;
use crate::metrics::usage::{TokenUsage, UsageSnapshot, UsageTotals};
use crate::ports::calendar::LocalDate;
use crate::ports::clock::Timestamp;
use crate::ports::usage_store::{AlertsTold, UsageRecord};

/// Usage accounts, fed with the running total of the engine.
#[derive(Debug)]
pub struct UsageLedger {
    prices: PriceList,
    record: UsageRecord,
    session: UsageTotals,
    /// Engine total already accounted for.
    seen: UsageTotals,
    meter: CostMeter,
    minute: MinuteWindow,
    unsaved: bool,
}

impl UsageLedger {
    /// Accounts going on from `saved`, on `today`.
    pub fn new(prices: PriceList, today: LocalDate, saved: Option<UsageRecord>) -> Self {
        let mut ledger = Self {
            prices,
            record: saved.unwrap_or_else(|| UsageRecord::starting(today)),
            session: UsageTotals::default(),
            seen: UsageTotals::default(),
            meter: CostMeter::default(),
            minute: MinuteWindow::default(),
            unsaved: false,
        };
        ledger.roll_over(today);
        ledger
    }

    /// Moves the accounts to `today` if it is another day: a day or a month
    /// not seen lately starts from zero. Returns whether the day changed.
    pub fn roll_over(&mut self, today: LocalDate) -> bool {
        let moved = self.record.move_to(today);
        if moved {
            // The minute before midnight is not part of the new day's peak.
            self.minute = MinuteWindow::default();
            self.unsaved = true;
        }
        moved
    }

    /// Goes on from `saved`, read late: what was counted meanwhile is added
    /// to it.
    pub fn add_to_saved(&mut self, saved: UsageRecord) {
        let counted = std::mem::replace(&mut self.record, saved);
        self.record.add(counted);
        self.unsaved = true;
    }

    /// Starts the session's account afresh.
    pub fn start_session(&mut self) {
        self.session = UsageTotals::default();
    }

    /// Accounts for what was used since the last call, `total` being the
    /// engine's running total at `now`; it costs only with a `paid` key.
    pub fn account(&mut self, now: Timestamp, total: UsageTotals, paid: bool) {
        let tokens = TokenUsage {
            input_tokens: total
                .tokens
                .input_tokens
                .saturating_sub(self.seen.tokens.input_tokens),
            output_tokens: total
                .tokens
                .output_tokens
                .saturating_sub(self.seen.tokens.output_tokens),
        };
        let sent_audio = total.sent_audio.saturating_sub(self.seen.sent_audio);
        self.seen = total;
        if tokens == TokenUsage::default() && sent_audio.is_zero() {
            return;
        }
        let cost = if paid {
            self.meter.charge(tokens, &self.prices)
        } else {
            UsdMicros::ZERO
        };
        let used = UsageTotals {
            tokens,
            sent_audio,
            cost,
        };
        self.add(used);
        let minute = self.minute.add(now, tokens.input_tokens);
        self.record.peak_input_per_minute = self.record.peak_input_per_minute.max(minute);
    }

    /// Accounts for a typed text that used `tokens`. The peak per minute
    /// stays that of the voice: another model translates texts, with its own
    /// limits.
    pub fn account_text(&mut self, tokens: TokenUsage, paid: bool) {
        if tokens == TokenUsage::default() {
            return;
        }
        let cost = if paid {
            self.meter.charge_text(tokens, &self.prices)
        } else {
            UsdMicros::ZERO
        };
        self.add(UsageTotals {
            tokens,
            cost,
            ..UsageTotals::default()
        });
    }

    fn add(&mut self, used: UsageTotals) {
        for account in [
            &mut self.session,
            &mut self.record.today,
            &mut self.record.month,
        ] {
            *account = account.saturating_add(used);
        }
        self.unsaved = true;
    }

    /// Figures to show.
    pub fn snapshot(&self) -> UsageSnapshot {
        UsageSnapshot {
            session: self.session,
            today: self.record.today,
            month: self.record.month,
            peak_input_per_minute: self.record.peak_input_per_minute,
        }
    }

    /// Accounts to save.
    pub fn record(&self) -> &UsageRecord {
        &self.record
    }

    /// Spending alerts already given for the day and the month.
    pub fn told(&self) -> AlertsTold {
        self.record.told
    }

    /// Records the spending alerts given.
    pub fn set_told(&mut self, told: AlertsTold) {
        if told != self.record.told {
            self.record.told = told;
            self.unsaved = true;
        }
    }

    /// Whether the accounts changed since they were last saved.
    pub fn is_unsaved(&self) -> bool {
        self.unsaved
    }

    /// The accounts as they are now are saved.
    pub fn mark_saved(&mut self) {
        self.unsaved = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn prices() -> PriceList {
        PriceList {
            input_per_million: UsdMicros(3_500_000),
            output_per_million: UsdMicros(21_000_000),
            text_input_per_million: UsdMicros(300_000),
            text_output_per_million: UsdMicros(2_500_000),
            ..PriceList::default()
        }
    }

    fn date(month: u8, day: u8) -> LocalDate {
        LocalDate::new(2026, month, day).unwrap()
    }

    fn at(secs: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_secs(secs))
    }

    fn used(input_tokens: u64) -> UsageTotals {
        UsageTotals {
            tokens: TokenUsage {
                input_tokens,
                output_tokens: 0,
            },
            sent_audio: Duration::from_millis(40 * input_tokens),
            cost: UsdMicros::ZERO,
        }
    }

    #[test]
    fn adds_only_what_is_new_to_every_account() {
        let mut ledger = UsageLedger::new(prices(), date(11, 5), None);
        ledger.account(at(0), used(1_000), true);
        ledger.account(at(1), used(1_000), true);
        ledger.start_session();
        ledger.account(at(2), used(3_000), true);
        let shown = ledger.snapshot();
        assert_eq!(shown.session.tokens.input_tokens, 2_000);
        assert_eq!(shown.session.cost, UsdMicros(7_000));
        assert_eq!(shown.today.tokens.input_tokens, 3_000);
        assert_eq!(shown.month.cost, UsdMicros(10_500));
        assert_eq!(shown.month.sent_audio, Duration::from_secs(120));
    }

    #[test]
    fn a_free_key_costs_nothing() {
        let mut ledger = UsageLedger::new(prices(), date(11, 5), None);
        ledger.account(at(0), used(1_000), false);
        assert_eq!(ledger.snapshot().month.cost, UsdMicros::ZERO);
        assert_eq!(ledger.snapshot().month.tokens.input_tokens, 1_000);
        // Nor once the paid key takes over.
        ledger.account(at(1), used(2_000), true);
        assert_eq!(ledger.snapshot().month.cost, UsdMicros(3_500));
    }

    #[test]
    fn a_typed_text_costs_its_own_price_and_leaves_the_voice_alone() {
        let mut ledger = UsageLedger::new(prices(), date(11, 5), None);
        ledger.account(at(0), used(1_000), true);
        ledger.mark_saved();
        let text = TokenUsage {
            input_tokens: 1_000,
            output_tokens: 100,
        };
        ledger.account_text(text, true);
        assert!(ledger.is_unsaved());
        let shown = ledger.snapshot();
        assert_eq!(shown.session.cost, UsdMicros(3_500 + 300 + 250));
        assert_eq!(shown.month.tokens.input_tokens, 2_000);
        assert_eq!(shown.peak_input_per_minute, 1_000);
        // The voice goes on from its own total.
        ledger.account(at(1), used(2_000), true);
        assert_eq!(ledger.snapshot().today.tokens.input_tokens, 3_000);
        // Free: counted, not priced.
        ledger.account_text(text, false);
        assert_eq!(ledger.snapshot().today.tokens.input_tokens, 4_000);
        assert_eq!(ledger.snapshot().today.cost, UsdMicros(7_000 + 550));
    }

    #[test]
    fn midnight_resets_the_day_and_the_first_the_month() {
        let mut ledger = UsageLedger::new(prices(), date(11, 29), None);
        ledger.account(at(0), used(1_000), true);
        ledger.set_told(AlertsTold {
            day: true,
            month: true,
        });
        assert!(!ledger.roll_over(date(11, 29)));
        assert!(ledger.roll_over(date(11, 30)));
        let shown = ledger.snapshot();
        assert_eq!(shown.today, UsageTotals::default());
        assert_eq!(shown.peak_input_per_minute, 0);
        assert_eq!(shown.month.tokens.input_tokens, 1_000);
        assert_eq!(shown.session.tokens.input_tokens, 1_000);
        assert_eq!(
            ledger.told(),
            AlertsTold {
                day: false,
                month: true
            }
        );
        assert!(ledger.roll_over(date(12, 1)));
        assert_eq!(ledger.snapshot().month, UsageTotals::default());
        assert_eq!(ledger.told(), AlertsTold::default());
    }

    #[test]
    fn saved_accounts_go_on_or_start_afresh() {
        let mut first = UsageLedger::new(prices(), date(11, 5), None);
        first.account(at(0), used(1_000), true);
        let saved = first.record().clone();
        let same_day = UsageLedger::new(prices(), date(11, 5), Some(saved.clone())).snapshot();
        assert_eq!(same_day.today.cost, UsdMicros(3_500));
        assert_eq!(same_day.session, UsageTotals::default());
        let next_month = UsageLedger::new(prices(), date(12, 5), Some(saved));
        assert_eq!(next_month.snapshot(), UsageSnapshot::default());
    }

    #[test]
    fn a_date_that_jumps_and_comes_back_loses_nothing() {
        for away in [date(11, 4), date(10, 31), date(12, 25)] {
            let mut ledger = UsageLedger::new(prices(), date(11, 5), None);
            ledger.account(at(0), used(1_000), true);
            let before = ledger.snapshot();
            ledger.roll_over(away);
            ledger.roll_over(date(11, 5));
            assert_eq!(ledger.snapshot(), before, "back from {away:?}");
        }
    }

    #[test]
    fn accounts_read_late_are_added_to() {
        let mut first = UsageLedger::new(prices(), date(11, 5), None);
        first.account(at(0), used(1_000), true);
        let mut late = UsageLedger::new(prices(), date(11, 6), None);
        late.account(at(0), used(2_000), true);
        late.add_to_saved(first.record().clone());
        let shown = late.snapshot();
        assert_eq!(shown.session.tokens.input_tokens, 2_000);
        assert_eq!(shown.today.tokens.input_tokens, 2_000);
        assert_eq!(shown.month.tokens.input_tokens, 3_000);
        // The running total of the engine is not counted twice.
        late.account(at(1), used(2_500), true);
        assert_eq!(late.snapshot().month.tokens.input_tokens, 3_500);
    }

    #[test]
    fn the_minute_before_midnight_is_not_in_the_new_days_peak() {
        let mut ledger = UsageLedger::new(prices(), date(11, 5), None);
        ledger.account(at(0), used(1_000), false);
        ledger.roll_over(date(11, 6));
        ledger.account(at(10), used(1_100), false);
        assert_eq!(ledger.snapshot().peak_input_per_minute, 100);
    }

    #[test]
    fn the_peak_is_the_busiest_sliding_minute() {
        let mut ledger = UsageLedger::new(prices(), date(11, 5), None);
        for (secs, total) in [(0, 100), (59, 300), (60, 350), (200, 400)] {
            ledger.account(at(secs), used(total), false);
        }
        assert_eq!(ledger.snapshot().peak_input_per_minute, 300);
    }
}
