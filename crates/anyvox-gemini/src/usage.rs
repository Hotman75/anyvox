//! Usage normalisation.
//!
//! Observed on the real service: every `usageMetadata` reports the tokens
//! of its own interval (25 input and 25 output tokens about once per second
//! of audio), not a running total; the sum over a session matches the
//! console. The core expects running totals, so they are summed here.

use anyvox_core::metrics::usage::TokenUsage;

/// Running usage totals of one session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UsageAccumulator {
    total: TokenUsage,
}

impl UsageAccumulator {
    /// Adds one report and returns the new running total.
    pub(crate) fn add(&mut self, delta: TokenUsage) -> TokenUsage {
        self.total = self.total.saturating_add(delta);
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_per_message_reports() {
        let mut usage = UsageAccumulator::default();
        let delta = TokenUsage {
            input_tokens: 25,
            output_tokens: 25,
        };
        usage.add(delta);
        assert_eq!(
            usage.add(delta),
            TokenUsage {
                input_tokens: 50,
                output_tokens: 50
            }
        );
    }
}
