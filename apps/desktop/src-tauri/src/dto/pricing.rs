//! What the interface needs of the price list: its date and the free tier's
//! limit. The prices stay in the core, which computes the costs.

use anyvox_core::config::pricing::PriceList;
use serde::Serialize;

/// Date of the prices and limit of the free tier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingDto {
    /// Day the prices were read (`YYYY-MM-DD`).
    pub retrieved: String,
    /// Input tokens the free tier accepts per minute.
    pub free_input_tokens_per_minute: u64,
}

impl From<PriceList> for PricingDto {
    fn from(prices: PriceList) -> Self {
        Self {
            retrieved: prices.retrieved,
            free_input_tokens_per_minute: prices.free_input_tokens_per_minute,
        }
    }
}
