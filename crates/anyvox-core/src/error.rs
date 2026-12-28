//! Error codes emitted by the core and its ports.
//!
//! The core never produces user-facing text: the interface maps each code to a
//! translated message through [`ErrorCode::as_str`]. Adapters keep any raw
//! detail (server reasons, OS errors) to themselves and never put keys, audio
//! or translated text in it.

use std::fmt;

/// Stable, language-neutral error identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCode {
    /// No API key is stored.
    ApiKeyMissing,
    /// The service rejected the API key.
    ApiKeyRejected,
    /// The service wants the key's project verified first (the key itself is
    /// good).
    KeyVerificationRequired,
    /// The service stopped the key's project over its billing.
    BillingStopped,
    /// The service reported an exhausted quota.
    QuotaExceeded,
    /// The local monthly spending cap is reached.
    BudgetReached,
    /// The service rejected the session configuration.
    ConfigurationRejected,
    /// The selected voice is not in the list of known voices.
    VoiceUnknown,
    /// The service declined to translate a typed text.
    TextRefused,
    /// The service does not translate typed texts with this key or from here.
    TextUnavailable,
    /// Network failure or unreachable service.
    Network,
    /// Unexpected or malformed message from the service.
    Protocol,
    /// The requested audio device does not exist.
    DeviceNotFound,
    /// An audio device in use disappeared.
    DeviceLost,
    /// An audio device exists but cannot be opened.
    DeviceUnavailable,
    /// Per-application audio capture is not supported on this system.
    AppCaptureUnsupported,
    /// The selected application is not producing audio or no longer exists.
    AppNotFound,
    /// No virtual microphone (virtual cable) is installed.
    VirtualMicMissing,
    /// The virtual microphone is the system default recording device.
    VirtualMicIsDefault,
    /// The system credential store is not usable.
    SecretStoreUnavailable,
    /// Settings could not be read or written.
    SettingsUnavailable,
    /// The saved usage could not be read or written: the counts go on in
    /// memory, and reading or writing is tried again later.
    UsageUnavailable,
    /// The saved usage made no sense: it was put aside, and the counts start
    /// from zero.
    UsageInvalid,
    /// The key in use cannot change while a translation or a "try my
    /// voice" trial is running.
    KeySwitchBusy,
    /// The volume of the listened application cannot be read or changed
    /// (the "listen" mode goes on, without lowering it).
    AppVolumeUnavailable,
    /// The journal of applications' own volume cannot be read or saved
    /// (the "listen" mode goes on, without lowering the application).
    VolumeJournalUnavailable,
    /// This setting cannot change while the mode it belongs to is
    /// translating (the application listened to, for instance).
    LockedWhileLive,
    /// The recording kept in memory reached its bound: translation stopped
    /// (the "speak" mode with a file as output).
    RecordingFull,
    /// No recording to save: nothing was recorded, or it was discarded.
    RecordingUnavailable,
    /// Translation did not start: it would record over the recording kept
    /// in memory, which is to be saved or deleted first (the "speak" mode
    /// with a file as output).
    RecordingPending,
    /// Nothing was heard for a long time: translation was switched off.
    IdleStopped,
    /// Invariant violation inside Anyvox.
    Internal,
}

impl ErrorCode {
    /// Every code, in declaration order.
    pub const ALL: [ErrorCode; 32] = [
        Self::ApiKeyMissing,
        Self::ApiKeyRejected,
        Self::KeyVerificationRequired,
        Self::BillingStopped,
        Self::QuotaExceeded,
        Self::BudgetReached,
        Self::ConfigurationRejected,
        Self::VoiceUnknown,
        Self::TextRefused,
        Self::TextUnavailable,
        Self::Network,
        Self::Protocol,
        Self::DeviceNotFound,
        Self::DeviceLost,
        Self::DeviceUnavailable,
        Self::AppCaptureUnsupported,
        Self::AppNotFound,
        Self::VirtualMicMissing,
        Self::VirtualMicIsDefault,
        Self::SecretStoreUnavailable,
        Self::SettingsUnavailable,
        Self::UsageUnavailable,
        Self::UsageInvalid,
        Self::KeySwitchBusy,
        Self::AppVolumeUnavailable,
        Self::VolumeJournalUnavailable,
        Self::LockedWhileLive,
        Self::RecordingFull,
        Self::RecordingUnavailable,
        Self::RecordingPending,
        Self::IdleStopped,
        Self::Internal,
    ];

    /// Whether a stream is missing or failed (a device, the cable or the
    /// application listened to): over once the streams are open again,
    /// whatever the session does meanwhile.
    pub const fn is_stream_error(self) -> bool {
        matches!(
            self,
            Self::DeviceNotFound
                | Self::AppNotFound
                | Self::AppCaptureUnsupported
                | Self::DeviceLost
                | Self::DeviceUnavailable
                | Self::VirtualMicMissing
        )
    }

    /// Stable identifier used as a translation key by the interface.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ApiKeyMissing => "api_key_missing",
            Self::ApiKeyRejected => "api_key_rejected",
            Self::KeyVerificationRequired => "key_verification_required",
            Self::BillingStopped => "billing_stopped",
            Self::QuotaExceeded => "quota_exceeded",
            Self::BudgetReached => "budget_reached",
            Self::ConfigurationRejected => "configuration_rejected",
            Self::VoiceUnknown => "voice_unknown",
            Self::TextRefused => "text_refused",
            Self::TextUnavailable => "text_unavailable",
            Self::Network => "network",
            Self::Protocol => "protocol",
            Self::DeviceNotFound => "device_not_found",
            Self::DeviceLost => "device_lost",
            Self::DeviceUnavailable => "device_unavailable",
            Self::AppCaptureUnsupported => "app_capture_unsupported",
            Self::AppNotFound => "app_not_found",
            Self::VirtualMicMissing => "virtual_mic_missing",
            Self::VirtualMicIsDefault => "virtual_mic_is_default",
            Self::SecretStoreUnavailable => "secret_store_unavailable",
            Self::SettingsUnavailable => "settings_unavailable",
            Self::UsageUnavailable => "usage_unavailable",
            Self::UsageInvalid => "usage_invalid",
            Self::KeySwitchBusy => "key_switch_busy",
            Self::AppVolumeUnavailable => "app_volume_unavailable",
            Self::VolumeJournalUnavailable => "volume_journal_unavailable",
            Self::LockedWhileLive => "locked_while_live",
            Self::RecordingFull => "recording_full",
            Self::RecordingUnavailable => "recording_unavailable",
            Self::RecordingPending => "recording_pending",
            Self::IdleStopped => "idle_stopped",
            Self::Internal => "internal",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for ErrorCode {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn identifiers_are_unique() {
        let ids: HashSet<_> = ErrorCode::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(ids.len(), ErrorCode::ALL.len());
    }

    #[test]
    fn identifiers_are_snake_case_ascii() {
        for code in ErrorCode::ALL {
            assert!(
                code.as_str()
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_'),
                "{code}"
            );
        }
    }
}
