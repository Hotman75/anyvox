//! Fields of the version 1 settings file renamed or replaced after it
//! shipped: reading still understands the old shape, writing uses only the
//! new one.
//!
//! - `call_scope` (`"both"`, `"mine"`, `"other"`) replaced the two booleans
//!   `outbound_enabled` and `inbound_enabled`;
//! - `original_volume_percent` replaced `listen_volume_percent`;
//! - `voice_outbound` replaced `voice`, which both directions shared.
//! - `voice_heard` replaced `voice_inbound`, which is no longer read: a
//!   voice heard chosen before the choice was taken away is forgotten.

use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::original_volume::{DEFAULT_ORIGINAL_VOLUME, floored};
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::config::volume::Volume;

use crate::settings_voice::VoiceV1;

/// Voice read from the file: its own field, else the former one both
/// directions shared, else the default.
pub(crate) fn read_voice(own: Option<&VoiceV1>, former: Option<&VoiceV1>) -> VoiceChoice {
    own.or(former)
        .map_or_else(VoiceChoice::default, VoiceV1::to_choice)
}

/// Name of `scope` in the file.
pub(crate) fn call_scope_name(scope: CallScope) -> &'static str {
    match scope {
        CallScope::Both => "both",
        CallScope::Mine => "mine",
        CallScope::Other => "other",
    }
}

fn parse_call_scope(name: &str) -> Option<CallScope> {
    match name {
        "both" => Some(CallScope::Both),
        "mine" => Some(CallScope::Mine),
        "other" => Some(CallScope::Other),
        _ => None,
    }
}

/// Call scope read from the file: `scope` when present (an unknown value
/// becomes the default), otherwise deduced from the former booleans (one
/// missing alone counts as on, as it was by default); nothing at all is the
/// default.
pub(crate) fn read_call_scope(
    scope: Option<&str>,
    outbound_enabled: Option<bool>,
    inbound_enabled: Option<bool>,
) -> CallScope {
    match (scope, outbound_enabled, inbound_enabled) {
        (Some(name), _, _) => parse_call_scope(name).unwrap_or_default(),
        (None, None, None) => CallScope::default(),
        (None, outbound, inbound) => {
            CallScope::from_directions(outbound.unwrap_or(true), inbound.unwrap_or(true))
        }
    }
}

/// Original volume read from the file: the new field, else the former
/// "listen" one, else the default; never under the floor.
pub(crate) fn read_original_volume(original: Option<u8>, former: Option<u8>) -> Volume {
    original
        .or(former)
        .map_or(DEFAULT_ORIGINAL_VOLUME, |percent| {
            floored(Volume::from_percent(percent))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_scope_names_round_trip() {
        for scope in [CallScope::Both, CallScope::Mine, CallScope::Other] {
            assert_eq!(
                read_call_scope(Some(call_scope_name(scope)), None, None),
                scope
            );
        }
    }

    #[test]
    fn unknown_call_scope_is_the_default() {
        assert_eq!(
            read_call_scope(Some("theirs"), Some(true), Some(false)),
            CallScope::Other
        );
    }

    #[test]
    fn former_booleans_give_the_scope() {
        let cases = [
            (None, None, CallScope::Other),
            (Some(true), Some(true), CallScope::Both),
            (Some(false), Some(false), CallScope::Both),
            (Some(true), Some(false), CallScope::Mine),
            (Some(false), Some(true), CallScope::Other),
            (Some(false), None, CallScope::Other),
            (None, Some(false), CallScope::Mine),
        ];
        for (outbound, inbound, scope) in cases {
            assert_eq!(read_call_scope(None, outbound, inbound), scope);
        }
    }

    #[test]
    fn original_volume_prefers_the_new_field() {
        assert_eq!(read_original_volume(Some(40), Some(60)).percent(), 40);
        assert_eq!(read_original_volume(None, Some(60)).percent(), 60);
        assert_eq!(read_original_volume(None, None), DEFAULT_ORIGINAL_VOLUME);
        assert_eq!(read_original_volume(Some(1), None).percent(), 5);
    }
}
