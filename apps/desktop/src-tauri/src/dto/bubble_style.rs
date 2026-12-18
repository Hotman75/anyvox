//! How much the floating bubble shows, as stable camelCase names.

use anyvox_core::config::bubble_style::BubbleStyle;
use serde::{Deserialize, Serialize};

/// Look of the floating bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BubbleStyleDto {
    /// Every control, with words.
    Full,
    /// The smallest bubble.
    Compact,
}

impl From<BubbleStyle> for BubbleStyleDto {
    fn from(style: BubbleStyle) -> Self {
        match style {
            BubbleStyle::Full => Self::Full,
            BubbleStyle::Compact => Self::Compact,
        }
    }
}

impl From<BubbleStyleDto> for BubbleStyle {
    fn from(style: BubbleStyleDto) -> Self {
        match style {
            BubbleStyleDto::Full => Self::Full,
            BubbleStyleDto::Compact => Self::Compact,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_are_stable_both_ways() {
        for (style, name) in [
            (BubbleStyle::Full, "full"),
            (BubbleStyle::Compact, "compact"),
        ] {
            let dto = BubbleStyleDto::from(style);
            assert_eq!(serde_json::to_value(dto).unwrap(), json!(name));
            let back: BubbleStyleDto = serde_json::from_value(json!(name)).unwrap();
            assert_eq!(BubbleStyle::from(back), style);
        }
        assert!(serde_json::from_value::<BubbleStyleDto>(json!("tiny")).is_err());
    }
}
