//! Token usage reported by sessions and accumulated totals.

use std::time::Duration;

use crate::metrics::cost::UsdMicros;

/// Token counts for audio sent to and received from the service.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TokenUsage {
    /// Input (prompt) tokens.
    pub input_tokens: u64,
    /// Output (response) tokens.
    pub output_tokens: u64,
}

impl TokenUsage {
    /// Component-wise saturating sum.
    pub const fn saturating_add(self, other: Self) -> Self {
        Self {
            input_tokens: self.input_tokens.saturating_add(other.input_tokens),
            output_tokens: self.output_tokens.saturating_add(other.output_tokens),
        }
    }
}

/// Totals over one period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UsageTotals {
    /// Tokens reported by the service.
    pub tokens: TokenUsage,
    /// Audio duration sent to the service.
    pub sent_audio: Duration,
    /// Estimated cost from the dated price list.
    pub cost: UsdMicros,
}

/// Usage over the current session, day and month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UsageSnapshot {
    /// Since translation was last switched on.
    pub session: UsageTotals,
    /// Since local midnight.
    pub today: UsageTotals,
    /// Since the start of the calendar month.
    pub month: UsageTotals,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_tokens() {
        let a = TokenUsage {
            input_tokens: 25,
            output_tokens: 25,
        };
        assert_eq!(
            a.saturating_add(a),
            TokenUsage {
                input_tokens: 50,
                output_tokens: 50
            }
        );
    }
}
