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

impl UsageTotals {
    /// Field-wise saturating sum (both directions, for instance).
    pub fn saturating_add(self, other: Self) -> Self {
        Self {
            tokens: self.tokens.saturating_add(other.tokens),
            sent_audio: self.sent_audio.saturating_add(other.sent_audio),
            cost: self.cost.saturating_add(other.cost),
        }
    }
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
    /// Most input tokens used within a minute today, what the free tier
    /// limits.
    pub peak_input_per_minute: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_totals() {
        let a = UsageTotals {
            tokens: TokenUsage {
                input_tokens: 1,
                output_tokens: 2,
            },
            sent_audio: Duration::from_secs(3),
            cost: UsdMicros(4),
        };
        let sum = a.saturating_add(a);
        assert_eq!(sum.tokens.output_tokens, 4);
        assert_eq!(sum.sent_audio, Duration::from_secs(6));
        assert_eq!(sum.cost, UsdMicros(8));
    }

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
