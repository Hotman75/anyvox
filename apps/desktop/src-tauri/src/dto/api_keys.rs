//! Which API keys are stored and which one is in use. Never the keys.

use anyvox_core::api::api_keys::ApiKeysSnapshot;
use anyvox_core::config::key_slot::KeySlot;
use serde::{Deserialize, Serialize};

/// Slot of an API key: `"free"` or `"paid"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeySlotDto {
    /// Free-tier key.
    Free,
    /// Paid-tier key.
    Paid,
}

impl From<KeySlot> for KeySlotDto {
    fn from(slot: KeySlot) -> Self {
        match slot {
            KeySlot::Free => Self::Free,
            KeySlot::Paid => Self::Paid,
        }
    }
}

impl From<KeySlotDto> for KeySlot {
    fn from(slot: KeySlotDto) -> Self {
        match slot {
            KeySlotDto::Free => Self::Free,
            KeySlotDto::Paid => Self::Paid,
        }
    }
}

/// Presence of each key and the slot in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeysDto {
    /// Whether a free-tier key is stored.
    pub free: bool,
    /// Whether a paid-tier key is stored.
    pub paid: bool,
    /// Slot the next connection uses.
    pub active: KeySlotDto,
}

impl From<ApiKeysSnapshot> for ApiKeysDto {
    fn from(keys: ApiKeysSnapshot) -> Self {
        Self {
            free: keys.free,
            paid: keys.paid,
            active: keys.active.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_are_lower_case_both_ways() {
        let keys = ApiKeysSnapshot {
            free: true,
            paid: false,
            active: KeySlot::Free,
        };
        assert_eq!(
            serde_json::to_value(ApiKeysDto::from(keys)).unwrap(),
            json!({ "free": true, "paid": false, "active": "free" })
        );
        let paid: KeySlotDto = serde_json::from_value(json!("paid")).unwrap();
        assert_eq!(KeySlot::from(paid), KeySlot::Paid);
        assert!(serde_json::from_value::<KeySlotDto>(json!("gold")).is_err());
    }
}
