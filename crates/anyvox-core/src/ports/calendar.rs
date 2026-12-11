//! Local calendar date port, used to roll daily and monthly usage over at
//! local midnight and at the start of a month.

use std::fmt;

/// Calendar date in the user's local time zone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalDate {
    year: i32,
    month: u8,
    day: u8,
}

impl LocalDate {
    /// Builds a date; `None` if `month` or `day` is out of range for that month.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let valid = (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month);
        valid.then_some(Self { year, month, day })
    }

    /// Year.
    pub const fn year(self) -> i32 {
        self.year
    }

    /// Month, 1 to 12.
    pub const fn month(self) -> u8 {
        self.month
    }

    /// Day of the month, from 1.
    pub const fn day(self) -> u8 {
        self.day
    }

    /// Whether both dates fall in the same calendar month.
    pub const fn same_month(self, other: Self) -> bool {
        self.year == other.year && self.month == other.month
    }
}

impl fmt::Debug for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Source of the local date (time zone handled by the adapter).
pub trait Calendar: Send + Sync {
    /// Today's local date.
    fn today(&self) -> LocalDate;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_dates() {
        assert!(LocalDate::new(2028, 2, 29).is_some());
        assert!(LocalDate::new(2026, 2, 29).is_none());
        assert!(LocalDate::new(2026, 13, 1).is_none());
        assert!(LocalDate::new(2026, 4, 31).is_none());
        assert!(LocalDate::new(2026, 12, 0).is_none());
    }

    #[test]
    fn compares_months() {
        let a = LocalDate::new(2026, 12, 1).unwrap();
        let b = LocalDate::new(2026, 12, 31).unwrap();
        let c = LocalDate::new(2027, 1, 1).unwrap();
        assert!(a.same_month(b));
        assert!(!b.same_month(c));
        assert!(b < c);
        assert_eq!(format!("{c:?}"), "2027-01-01");
    }
}
