//! Spending thresholds: the daily one only warns, the monthly one may also
//! stop translation.

use crate::metrics::cost::UsdMicros;

/// Period a spending threshold covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpendingPeriod {
    /// The local day.
    Day,
    /// The calendar month.
    Month,
}

/// A threshold reached, told once per period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpendingAlert {
    /// Period whose threshold is reached.
    pub period: SpendingPeriod,
    /// Spent over the period so far.
    pub spent: UsdMicros,
    /// The threshold.
    pub cap: UsdMicros,
}

/// `cap`, zero meaning none.
pub fn normalized(cap: Option<UsdMicros>) -> Option<UsdMicros> {
    cap.filter(|cap| *cap != UsdMicros::ZERO)
}

/// Whether `spent` reaches `cap`, if there is one.
pub fn is_reached(spent: UsdMicros, cap: Option<UsdMicros>) -> bool {
    normalized(cap).is_some_and(|cap| spent >= cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reached_from_the_exact_amount_and_never_without_cap() {
        let cap = Some(UsdMicros(100));
        assert!(!is_reached(UsdMicros(99), cap));
        assert!(is_reached(UsdMicros(100), cap));
        assert!(!is_reached(UsdMicros(u64::MAX), None));
        assert!(!is_reached(UsdMicros::ZERO, Some(UsdMicros::ZERO)));
    }
}
