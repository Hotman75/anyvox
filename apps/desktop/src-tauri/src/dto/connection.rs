//! Connection quality of a direction, as a stable name and a cause code.

use anyvox_core::api::connection::ConnectionQuality;
use serde::Serialize;

/// Connection quality; `cause` is set only when unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDto {
    /// `normal`, `weak` or `unavailable`.
    pub quality: &'static str,
    /// Why translation is impossible (`no_internet`, `service_unreachable`,
    /// `key_missing`, `key_rejected`, `quota`, `budget`,
    /// `region_unsupported`, `language_unsupported`).
    pub cause: Option<&'static str>,
}

impl From<ConnectionQuality> for ConnectionDto {
    fn from(quality: ConnectionQuality) -> Self {
        let (quality, cause) = match quality {
            ConnectionQuality::Normal => ("normal", None),
            ConnectionQuality::Weak => ("weak", None),
            ConnectionQuality::Unavailable(cause) => ("unavailable", Some(cause.as_str())),
        };
        Self { quality, cause }
    }
}

#[cfg(test)]
mod tests {
    use anyvox_core::api::connection::UnavailableCause;

    use super::*;

    #[test]
    fn names_and_causes() {
        let normal = ConnectionDto::from(ConnectionQuality::Normal);
        assert_eq!((normal.quality, normal.cause), ("normal", None));
        let weak = ConnectionDto::from(ConnectionQuality::Weak);
        assert_eq!((weak.quality, weak.cause), ("weak", None));
        let quota = ConnectionDto::from(ConnectionQuality::Unavailable(UnavailableCause::Quota));
        assert_eq!((quota.quality, quota.cause), ("unavailable", Some("quota")));
        let json = serde_json::to_string(&quota).unwrap();
        assert_eq!(json, r#"{"quality":"unavailable","cause":"quota"}"#);
    }
}
