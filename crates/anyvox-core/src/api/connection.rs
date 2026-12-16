//! Connection quality of a direction, as shown to the user: normal, weak
//! (translation goes on, slower or with holes) or unavailable (nothing can
//! be translated, for a cause given as a code, never as text).

/// Why translation is impossible for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnavailableCause {
    /// No way to reach the service: no Internet access, name not resolved,
    /// connections timing out.
    NoInternet,
    /// The service is reached but refuses or fails to serve.
    ServiceUnreachable,
    /// No API key is stored.
    KeyMissing,
    /// The service rejected the API key.
    KeyRejected,
    /// The service wants the key's project verified first.
    VerificationRequired,
    /// The service stopped the key's project over its billing.
    BillingStopped,
    /// The service quota is exhausted.
    Quota,
    /// The local monthly spending cap is reached.
    Budget,
    /// The region is not supported by the service.
    RegionUnsupported,
    /// The service does not know the translation model any more.
    ModelUnavailable,
    /// The language (or the session configuration) is not supported.
    LanguageUnsupported,
}

impl UnavailableCause {
    /// Every cause, in declaration order.
    pub const ALL: [Self; 11] = [
        Self::NoInternet,
        Self::ServiceUnreachable,
        Self::KeyMissing,
        Self::KeyRejected,
        Self::VerificationRequired,
        Self::BillingStopped,
        Self::Quota,
        Self::Budget,
        Self::RegionUnsupported,
        Self::ModelUnavailable,
        Self::LanguageUnsupported,
    ];

    /// Stable code for the interface's translations.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoInternet => "no_internet",
            Self::ServiceUnreachable => "service_unreachable",
            Self::KeyMissing => "key_missing",
            Self::KeyRejected => "key_rejected",
            Self::VerificationRequired => "verification_required",
            Self::BillingStopped => "billing_stopped",
            Self::Quota => "quota",
            Self::Budget => "budget",
            Self::RegionUnsupported => "region_unsupported",
            Self::ModelUnavailable => "model_unavailable",
            Self::LanguageUnsupported => "language_unsupported",
        }
    }
}

/// Why translation goes on but badly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeakCause {
    /// The computer does not keep up: the output ran dry although there was
    /// nothing to wait for.
    Overloaded,
    /// The link to the service struggles: sessions lost repeatedly, or audio
    /// piling up (or dropped) before it is sent.
    Network,
    /// Translation comes late: slow answers, or translated audio waiting
    /// longer and longer to be played.
    Slow,
}

impl WeakCause {
    /// Every cause, in declaration order.
    pub const ALL: [Self; 3] = [Self::Overloaded, Self::Network, Self::Slow];

    /// Stable code for the interface's translations.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Overloaded => "overloaded",
            Self::Network => "network",
            Self::Slow => "slow",
        }
    }
}

/// Connection quality of one direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConnectionQuality {
    /// Nothing wrong seen (or translation off).
    #[default]
    Normal,
    /// Translation goes on, late or with holes.
    Weak(WeakCause),
    /// Translation is impossible for now.
    Unavailable(UnavailableCause),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_distinct_snake_case() {
        let mut codes: Vec<&str> = UnavailableCause::ALL
            .iter()
            .map(|c| c.as_str())
            .chain(WeakCause::ALL.iter().map(|c| c.as_str()))
            .collect();
        assert!(
            codes
                .iter()
                .all(|c| c.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_'))
        );
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(
            codes.len(),
            UnavailableCause::ALL.len() + WeakCause::ALL.len()
        );
    }

    #[test]
    fn default_is_normal() {
        assert_eq!(ConnectionQuality::default(), ConnectionQuality::Normal);
    }
}
