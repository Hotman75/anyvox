//! Local calendar driven by the test, to cross midnight and month ends.

use anyvox_core::ports::calendar::{Calendar, LocalDate};

use crate::shared::Shared;

/// [`Calendar`] whose date only changes when the test sets it. Clones share
/// the date.
#[derive(Clone, Debug)]
pub struct FakeCalendar {
    today: Shared<LocalDate>,
}

impl FakeCalendar {
    /// A calendar showing `today`.
    pub fn new(today: LocalDate) -> Self {
        Self {
            today: Shared::new(today),
        }
    }

    /// Changes the current local date.
    pub fn set_today(&self, today: LocalDate) {
        *self.today.lock() = today;
    }
}

impl Calendar for FakeCalendar {
    fn today(&self) -> LocalDate {
        *self.today.lock()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_moves_only_when_set_and_clones_share_it() {
        let first = LocalDate::new(2026, 1, 31).unwrap();
        let next = LocalDate::new(2026, 2, 1).unwrap();
        let calendar = FakeCalendar::new(first);
        let other = calendar.clone();
        assert_eq!(calendar.today(), first);
        other.set_today(next);
        assert_eq!(calendar.today(), next);
        assert!(!first.same_month(calendar.today()));
    }
}
