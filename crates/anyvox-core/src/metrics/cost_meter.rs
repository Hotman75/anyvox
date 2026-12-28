//! Turns tokens into money, keeping the fraction of a micro-dollar that
//! each conversion leaves so small steps add up exactly.

use crate::config::pricing::PriceList;
use crate::metrics::cost::UsdMicros;
use crate::metrics::usage::TokenUsage;

/// Tokens a price is given for.
const PRICE_UNIT: u128 = 1_000_000;

/// Running conversion of token counts into cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct CostMeter {
    /// What is left under a micro-dollar, in millionths of it.
    remainder: u128,
}

impl CostMeter {
    /// Cost of audio `tokens` at `prices`, with the remainder of the
    /// previous calls.
    pub fn charge(&mut self, tokens: TokenUsage, prices: &PriceList) -> UsdMicros {
        self.charge_at(tokens, prices.input_per_million, prices.output_per_million)
    }

    /// Same as [`CostMeter::charge`], for the tokens of a typed text.
    pub fn charge_text(&mut self, tokens: TokenUsage, prices: &PriceList) -> UsdMicros {
        self.charge_at(
            tokens,
            prices.text_input_per_million,
            prices.text_output_per_million,
        )
    }

    fn charge_at(&mut self, tokens: TokenUsage, input: UsdMicros, output: UsdMicros) -> UsdMicros {
        let part = |count: u64, price: UsdMicros| u128::from(count) * u128::from(price.0);
        // Two products of 64-bit figures: saturates only on absurd input.
        let due = part(tokens.input_tokens, input)
            .saturating_add(part(tokens.output_tokens, output))
            .saturating_add(self.remainder);
        self.remainder = due % PRICE_UNIT;
        UsdMicros(u64::try_from(due / PRICE_UNIT).unwrap_or(u64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prices() -> PriceList {
        PriceList {
            input_per_million: UsdMicros(3_500_000),
            output_per_million: UsdMicros(21_000_000),
            ..PriceList::default()
        }
    }

    fn tokens(input_tokens: u64, output_tokens: u64) -> TokenUsage {
        TokenUsage {
            input_tokens,
            output_tokens,
        }
    }

    #[test]
    fn small_steps_cost_as_much_as_one_large() {
        let mut steps = CostMeter::default();
        let sum: u64 = (0..1_001)
            .map(|_| steps.charge(tokens(1, 0), &prices()).0)
            .sum();
        let whole = CostMeter::default().charge(tokens(1_001, 0), &prices());
        assert_eq!(UsdMicros(sum), whole);
        assert_eq!(whole, UsdMicros(3_503), "3 503.5 rounded down");
        // The half left over is not lost.
        assert_eq!(steps.charge(tokens(1, 0), &prices()), UsdMicros(4));
    }

    #[test]
    fn input_and_output_have_their_own_price() {
        let cost = CostMeter::default().charge(tokens(1_000_000, 1_000_000), &prices());
        assert_eq!(cost, UsdMicros(24_500_000));
        assert_eq!(
            CostMeter::default().charge(tokens(5, 5), &PriceList::default()),
            UsdMicros::ZERO
        );
    }
}
