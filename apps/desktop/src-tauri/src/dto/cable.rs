//! The virtual cable's set-up, as the interface shows it.

use serde::Serialize;

use crate::cable_setup::{CableSetup, Presence};

/// Where the cable stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CablePresenceDto {
    /// Its devices are there.
    Ready,
    /// Installed, but its devices are not shown by Windows: a restart is
    /// probably needed.
    Hidden,
    /// Not installed.
    Absent,
    /// Windows could not tell.
    Unknown,
}

impl From<Presence> for CablePresenceDto {
    fn from(presence: Presence) -> Self {
        match presence {
            Presence::Ready => Self::Ready,
            Presence::Hidden => Self::Hidden,
            Presence::Absent => Self::Absent,
        }
    }
}

/// What the interface can offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CableSetupDto {
    /// Whether this copy of Anyvox holds VB-Audio's package.
    pub shipped: bool,
    /// Where the cable stands.
    pub presence: CablePresenceDto,
}

impl From<&CableSetup> for CableSetupDto {
    fn from(setup: &CableSetup) -> Self {
        Self {
            shipped: setup.is_shipped(),
            presence: setup
                .presence()
                .map_or(CablePresenceDto::Unknown, CablePresenceDto::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn sent_in_camel_case() {
        let dto = CableSetupDto {
            shipped: true,
            presence: Presence::Hidden.into(),
        };
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({ "shipped": true, "presence": "hidden" })
        );
    }
}
