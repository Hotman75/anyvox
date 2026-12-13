//! Which way a call is translated, as stable camelCase names.

use anyvox_core::config::call_scope::CallScope;
use serde::{Deserialize, Serialize};

/// Voices translated during a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallScopeDto {
    /// The user's voice and the other side's.
    Both,
    /// The user's voice only.
    Mine,
    /// The other side's voice only.
    Other,
}

impl From<CallScope> for CallScopeDto {
    fn from(scope: CallScope) -> Self {
        match scope {
            CallScope::Both => Self::Both,
            CallScope::Mine => Self::Mine,
            CallScope::Other => Self::Other,
        }
    }
}

impl From<CallScopeDto> for CallScope {
    fn from(scope: CallScopeDto) -> Self {
        match scope {
            CallScopeDto::Both => Self::Both,
            CallScopeDto::Mine => Self::Mine,
            CallScopeDto::Other => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_are_camel_case_both_ways() {
        for (dto, name) in [
            (CallScopeDto::Both, "both"),
            (CallScopeDto::Mine, "mine"),
            (CallScopeDto::Other, "other"),
        ] {
            assert_eq!(serde_json::to_value(dto).unwrap(), json!(name));
            assert_eq!(
                serde_json::from_value::<CallScopeDto>(json!(name)).unwrap(),
                dto
            );
            assert_eq!(CallScopeDto::from(CallScope::from(dto)), dto);
        }
    }
}
