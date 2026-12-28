//! Prices and free tier of the translation service. The figures are dated
//! data (`data/pricing.json`), never code.

use crate::metrics::cost::UsdMicros;

/// Price list read from the dated data file. The default one is empty:
/// nothing costs and no limit is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceList {
    /// Day the prices were read (`YYYY-MM-DD`).
    pub retrieved: String,
    /// Price of a million input audio tokens.
    pub input_per_million: UsdMicros,
    /// Price of a million output audio tokens.
    pub output_per_million: UsdMicros,
    /// Price of a million input tokens of a typed text.
    pub text_input_per_million: UsdMicros,
    /// Price of a million output tokens of its translation.
    pub text_output_per_million: UsdMicros,
    /// Input tokens the free tier accepts per minute.
    pub free_input_tokens_per_minute: u64,
}
