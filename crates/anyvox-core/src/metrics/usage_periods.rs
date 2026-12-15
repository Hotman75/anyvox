//! Moves a usage record from one date to another and adds two records up.
//!
//! The day and the month left are kept for a while: a date that jumps and
//! comes back (a clock set wrong, a time zone crossed) finds its totals, and
//! the alerts already given, as they were.

use crate::metrics::usage::UsageTotals;
use crate::ports::calendar::LocalDate;
use crate::ports::usage_store::{DayUsage, MonthUsage, RecentUsage, UsageRecord};

/// Days kept besides the current one.
const RECENT_DAYS: usize = 7;

/// Months kept besides the current one.
const RECENT_MONTHS: usize = 4;

impl UsageRecord {
    /// Makes `date` the day of the record: its day and its month go on from
    /// what is known of them, or start from zero. Returns whether the date
    /// changed.
    pub fn move_to(&mut self, date: LocalDate) -> bool {
        if date == self.date {
            return false;
        }
        // The target is taken out first: keeping the day left cannot push it
        // out of the list.
        let day = self.recent.take_day(date);
        self.recent.add_day(DayUsage {
            date: self.date,
            totals: self.today,
            peak_input_per_minute: self.peak_input_per_minute,
            told: self.told.day,
        });
        self.today = day.map(|day| day.totals).unwrap_or_default();
        self.peak_input_per_minute = day.map_or(0, |day| day.peak_input_per_minute);
        self.told.day = day.is_some_and(|day| day.told);
        if !date.same_month(self.date) {
            let month = self.recent.take_month(date);
            self.recent.add_month(MonthUsage {
                date: self.date,
                totals: self.month,
                told: self.told.month,
            });
            self.month = month.map(|month| month.totals).unwrap_or_default();
            self.told.month = month.is_some_and(|month| month.told);
        }
        self.date = date;
        true
    }

    /// Adds what `counted` holds, its date becoming the record's.
    pub fn add(&mut self, counted: UsageRecord) {
        self.move_to(counted.date);
        self.today = self.today.saturating_add(counted.today);
        self.month = self.month.saturating_add(counted.month);
        self.peak_input_per_minute = self
            .peak_input_per_minute
            .max(counted.peak_input_per_minute);
        self.told.day |= counted.told.day;
        self.told.month |= counted.told.month;
        for day in counted.recent.days {
            self.recent.add_day(day);
        }
        for month in counted.recent.months {
            self.recent.add_month(month);
        }
    }
}

impl RecentUsage {
    /// Keeps `day`, added to what is already known of it.
    fn add_day(&mut self, mut day: DayUsage) {
        if let Some(known) = self.take_day(day.date) {
            day.totals = day.totals.saturating_add(known.totals);
            day.peak_input_per_minute = day.peak_input_per_minute.max(known.peak_input_per_minute);
            day.told |= known.told;
        }
        // Unused days are left out, so that dates merely passed through push
        // nothing out.
        if day.totals != UsageTotals::default() || day.told {
            self.days.push(day);
        }
        let excess = self.days.len().saturating_sub(RECENT_DAYS);
        self.days.drain(..excess);
    }

    /// Keeps `month`, added to what is already known of it.
    fn add_month(&mut self, mut month: MonthUsage) {
        if let Some(known) = self.take_month(month.date) {
            month.totals = month.totals.saturating_add(known.totals);
            month.told |= known.told;
        }
        if month.totals != UsageTotals::default() || month.told {
            self.months.push(month);
        }
        let excess = self.months.len().saturating_sub(RECENT_MONTHS);
        self.months.drain(..excess);
    }

    fn take_day(&mut self, date: LocalDate) -> Option<DayUsage> {
        let at = self.days.iter().position(|day| day.date == date)?;
        Some(self.days.remove(at))
    }

    fn take_month(&mut self, date: LocalDate) -> Option<MonthUsage> {
        let at = self
            .months
            .iter()
            .position(|month| month.date.same_month(date))?;
        Some(self.months.remove(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::cost::UsdMicros;
    use crate::ports::usage_store::AlertsTold;

    fn date(year: i32, month: u8, day: u8) -> LocalDate {
        LocalDate::new(year, month, day).unwrap()
    }

    fn spent(cost: u64) -> UsageTotals {
        UsageTotals {
            cost: UsdMicros(cost),
            ..UsageTotals::default()
        }
    }

    /// 10 spent on `date`, 100 in its month, every alert given.
    fn used(date: LocalDate) -> UsageRecord {
        UsageRecord {
            today: spent(10),
            month: spent(100),
            peak_input_per_minute: 7,
            told: AlertsTold {
                day: true,
                month: true,
            },
            ..UsageRecord::starting(date)
        }
    }

    #[test]
    fn a_date_that_comes_back_finds_its_totals() {
        let home = date(2026, 12, 15);
        for away in [
            date(2026, 12, 14),
            date(2026, 12, 16),
            date(2026, 11, 30),
            date(2027, 1, 1),
            date(2099, 12, 15),
        ] {
            let mut record = used(home);
            assert!(record.move_to(away));
            assert_eq!(record.today, UsageTotals::default(), "{away:?}");
            assert!(!record.told.day);
            let same_month = away.same_month(home);
            assert_eq!(record.month, spent(if same_month { 100 } else { 0 }));
            assert_eq!(record.told.month, same_month);
            assert!(record.move_to(home));
            assert_eq!(record, used(home), "back from {away:?}");
        }
    }

    #[test]
    fn what_was_used_away_stays_there() {
        let (home, away) = (date(2026, 12, 15), date(2027, 2, 1));
        let mut record = used(home);
        record.move_to(away);
        record.today = spent(3);
        record.month = spent(3);
        record.move_to(home);
        assert_eq!((record.today, record.month), (spent(10), spent(100)));
        record.move_to(away);
        assert_eq!((record.today, record.month), (spent(3), spent(3)));
    }

    #[test]
    fn the_list_is_bounded_and_unused_dates_push_nothing_out() {
        let home = date(2026, 12, 15);
        let mut record = used(home);
        for year in 2030..2060 {
            record.move_to(date(year, 1, 1));
        }
        assert_eq!(record.recent.days.len(), 1);
        record.move_to(home);
        assert_eq!(record, used(home));
        for year in 2030..2060 {
            record.add(used(date(year, 1, 1)));
        }
        assert_eq!(record.recent.days.len(), RECENT_DAYS);
        assert_eq!(record.recent.months.len(), RECENT_MONTHS);
        // The oldest kept is found again, though the list is full.
        record.move_to(date(2055, 1, 1));
        assert_eq!(record.month, spent(100));
    }

    #[test]
    fn records_add_up_day_by_day_and_month_by_month() {
        // Counted over midnight and the first of the month.
        let (last, first) = (date(2026, 11, 30), date(2026, 12, 1));
        let mut counted = UsageRecord::starting(last);
        counted.today = spent(1);
        counted.month = spent(1);
        counted.move_to(first);
        counted.today = spent(2);
        counted.month = spent(2);
        let mut record = used(last);
        record.add(counted);
        assert_eq!(record.date, first);
        assert_eq!((record.today, record.month), (spent(2), spent(2)));
        assert_eq!(record.told, AlertsTold::default());
        record.move_to(last);
        assert_eq!((record.today, record.month), (spent(11), spent(101)));
        assert!(record.told.day && record.told.month);
    }
}
