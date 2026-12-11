//! Display currency. Exchange rates are data, not code.

use std::fmt;

/// ISO 4217 currency code (three uppercase ASCII letters, for example `EUR`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CurrencyCode(String);

impl CurrencyCode {
    /// Wraps a code, upper-casing it; `None` unless it is three ASCII letters.
    pub fn new(code: &str) -> Option<Self> {
        (code.len() == 3 && code.chars().all(|c| c.is_ascii_alphabetic()))
            .then(|| Self(code.to_ascii_uppercase()))
    }

    /// The code as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CurrencyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_three_letters_only() {
        assert_eq!(CurrencyCode::new("eur").unwrap().as_str(), "EUR");
        assert!(CurrencyCode::new("EU").is_none());
        assert!(CurrencyCode::new("E1R").is_none());
    }
}
