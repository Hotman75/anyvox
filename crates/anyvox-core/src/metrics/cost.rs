//! Monetary amounts. Prices themselves are dated data, not code.

/// Amount in millionths of a US dollar (the service bills in dollars).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UsdMicros(pub u64);

impl UsdMicros {
    /// Zero dollars.
    pub const ZERO: Self = Self(0);

    /// Sum that saturates instead of overflowing.
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// Value in dollars, for display only.
    pub fn as_usd(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_to_dollars() {
        assert_eq!(UsdMicros(2_210_000).as_usd(), 2.21);
        assert_eq!(
            UsdMicros(u64::MAX).saturating_add(UsdMicros(1)),
            UsdMicros(u64::MAX)
        );
    }
}
