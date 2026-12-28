//! Commands sent to the engine.

use std::path::PathBuf;
use std::sync::Arc;

use crate::api::reply::Reply;
use crate::config::bubble_style::BubbleStyle;
use crate::config::call_scope::CallScope;
use crate::config::close_action::CloseAction;
use crate::config::currency::CurrencyCode;
use crate::config::key_slot::KeySlot;
use crate::config::languages::{LanguageCode, LanguagePair};
use crate::config::mode::Mode;
use crate::config::received_as::ReceivedAs;
use crate::config::shortcut::Shortcut;
use crate::config::speak::{SpeakOutput, SpeakPlayback};
use crate::config::start_mode::StartMode;
use crate::config::theme::Theme;
use crate::config::voices::{VoiceChoice, VoiceName};
use crate::config::volume::Volume;
use crate::error::ErrorCode;
use crate::metrics::cost::UsdMicros;
use crate::metrics::usage::TokenUsage;
use crate::pipeline::recording::RecordedAudio;
use crate::ports::app_audio::AppId;
use crate::ports::devices::DeviceId;
use crate::ports::secrets::ApiKey;

/// Request to the engine. The tray, the global shortcut and the window all
/// go through the same commands.
#[derive(Debug)]
#[non_exhaustive]
pub enum EngineCommand {
    /// Switches translation on or off for the chains of the mode.
    SetTranslationEnabled(bool),
    /// Flips the global translation switch.
    ToggleTranslation,
    /// Pauses or resumes translation while it is on (an aside during a
    /// call): paused, nothing is sent nor played, the sessions staying open
    /// for a quick resume. Ignored while translation is off; switching it
    /// off ends the pause.
    SetTranslationPaused(bool),
    /// Flips the pause of translation (see
    /// [`EngineCommand::SetTranslationPaused`]).
    ToggleTranslationPaused,
    /// Chooses which way a call is translated. During a call only the
    /// chain concerned starts or stops; the other one goes on untouched.
    SetCallScope(CallScope),
    /// Changes the language pair (applied without a gap through a new session).
    SetLanguages(LanguagePair),
    /// Changes the voice of the user's translation, the one the others hear.
    SetVoice(VoiceChoice),
    /// Changes the voice of the others' translation, the one the user hears.
    SetInboundVoice(VoiceChoice),
    /// Selects the microphone; `None` follows the system default.
    SelectMicrophone(Option<DeviceId>),
    /// Selects the headphones; `None` follows the system default.
    SelectHeadphones(Option<DeviceId>),
    /// Selects the call application captured for the inbound direction.
    /// Refused with [`ErrorCode::LockedWhileLive`] (an error event) while
    /// translation is on in the call mode.
    SelectCallApp(Option<AppId>),
    /// Selects the application translated in the "listen" mode. Refused
    /// with [`ErrorCode::LockedWhileLive`] (an error event) while
    /// translation is on in the "listen" mode.
    SelectListenApp(Option<AppId>),
    /// Sets the level of the original sound (the listened or call
    /// application) while the translation plays (raised to 5 %).
    SetOriginalVolume(Volume),
    /// Sets or clears the daily spending threshold (zero clears it).
    SetDailyCap(Option<UsdMicros>),
    /// Sets or clears the monthly spending threshold (zero clears it).
    SetMonthlyCap(Option<UsdMicros>),
    /// Stops translation once the month's threshold is reached, or not.
    SetStopAtCap(bool),
    /// Shows a Windows notification when a threshold is reached, or not.
    SetNotifySpending(bool),
    /// Looks for updates of the application, or not.
    SetCheckUpdates(bool),
    /// Closes the message telling that the saved usage was reset; does
    /// nothing while it is only unread.
    DismissUsageReset,
    /// Chooses the mode the application starts in.
    SetStartMode(StartMode),
    /// Sets the global shortcut switching translation; `None` for none.
    SetToggleShortcut(Option<Shortcut>),
    /// Sets the global shortcut pausing and resuming translation; `None`
    /// for none.
    SetPauseShortcut(Option<Shortcut>),
    /// Sets the global shortcut opening and closing the floating typed
    /// translation; `None` for none.
    SetTypedShortcut(Option<Shortcut>),
    /// Keeps the floating typed translation above the other windows, or not.
    SetTypedPinned(bool),
    /// Sets the display currency; `None` follows the Windows region.
    SetCurrency(Option<CurrencyCode>),
    /// Sets the interface language; `None` follows the Windows display language.
    SetUiLanguage(Option<LanguageCode>),
    /// Shows or hides the floating pill while translating.
    SetPillVisible(bool),
    /// Replaces the favourite languages (repeats dropped, list bounded).
    SetFavoriteLanguages(Vec<LanguageCode>),
    /// Replaces the favourite voices (repeats dropped, list bounded).
    SetFavoriteVoices(Vec<VoiceName>),
    /// Chooses what closing the main window does.
    SetCloseAction(CloseAction),
    /// Chooses how much the floating bubble shows.
    SetBubbleStyle(BubbleStyle),
    /// Chooses how the user receives the other person's translation: voice,
    /// text or both. Applied at once.
    SetReceivedAs(ReceivedAs),
    /// Opens or closes the text panel.
    SetTextPanelOpen(bool),
    /// Tells whether the text panel can be read now. Not saved, and off at
    /// start: with text alone, the voice is heard while nothing shows the
    /// text, so the translation is never lost.
    SetTextVisible(bool),
    /// Shows or hides the subtitle band.
    SetSubtitlesShown(bool),
    /// Keeps the subtitle band above the other windows, or not.
    SetSubtitlesPinned(bool),
    /// Shows the user's own translated words in the band too, or not.
    SetSubtitlesOwnWords(bool),
    /// Tells whether the subtitle band can be read now; same rule as
    /// [`Self::SetTextVisible`].
    SetSubtitlesVisible(bool),
    /// Switches speaker mode on or off.
    SetSpeakerMode(bool),
    /// Sets the volume of the translation played to the user.
    SetTranslationVolume(Volume),
    /// Lets the user hear their own translation in the headphones, or not.
    SetHearOwnTranslation(bool),
    /// Sets the colour theme of the windows.
    SetTheme(Theme),
    /// Marks the first-use walkthrough as finished, or to be shown again.
    SetOnboardingDone(bool),
    /// Records whether the user accepted the consent notice.
    SetConsentAccepted(bool),
    /// Stores an API key in `slot`. It never comes back out of the engine.
    /// When the slot in use holds no key, `slot` becomes the one in use.
    SetApiKey {
        /// Slot to store the key in.
        slot: KeySlot,
        /// Key to store.
        key: ApiKey,
    },
    /// Stores an API key in `slot` and answers on `reply` once the
    /// credential store has taken it (or refused it, with its code) and the
    /// snapshot showing it is published. A refusal is reported only there,
    /// not as an error event; a stored key stays as it was.
    SetApiKeyConfirmed {
        /// Slot to store the key in.
        slot: KeySlot,
        /// Key to store.
        key: ApiKey,
        /// Outcome of the write.
        reply: Reply<Result<(), ErrorCode>>,
    },
    /// Deletes the key of a slot. Deleting the key in use switches to the
    /// other slot when it holds a key.
    ClearApiKey(KeySlot),
    /// Uses the key of a slot from now on: sessions opened with the
    /// previous key are closed. Answers on `reply`
    /// once the snapshot showing it is published; refused there (no error
    /// event) with [`ErrorCode::ApiKeyMissing`] when that slot holds no
    /// key, or [`ErrorCode::KeySwitchBusy`] while a translation or a "try
    /// my voice" trial runs.
    SelectApiKey {
        /// Slot to use.
        slot: KeySlot,
        /// Outcome of the switch.
        reply: Reply<Result<(), ErrorCode>>,
    },
    /// Starts or stops level events (only while a window listens).
    SetLevelsSubscribed(bool),
    /// Switches to another mode, stopping the current one (leaving the
    /// call mode switches translation off). Not saved.
    SetMode(Mode),
    /// Finishes the recording of "try my voice": its translation plays once
    /// complete, then the engine goes back to the call mode and the
    /// snapshot says how it ended. Does nothing in another mode.
    FinishTryVoice,
    /// Chooses where the "speak" mode plays its translation: a device, or
    /// memory for a file. Refused with [`ErrorCode::LockedWhileLive`] (an
    /// error event) while the "speak" mode translates.
    SetSpeakOutput(SpeakOutput),
    /// Chooses how the "speak" mode plays on a device: continuously or
    /// sentence by sentence. Refused like [`EngineCommand::SetSpeakOutput`].
    SetSpeakPlayback(SpeakPlayback),
    /// Closes the microphone while the "speak" mode's own translation plays
    /// continuously on a device (on by default), or not (the user listens
    /// with headphones). Applied at once, even while translating.
    SetSpeakEchoGuard(bool),
    /// Sets the folder last used to save a recording; `None` forgets it.
    SetRecordingFolder(Option<PathBuf>),
    /// Lends the stopped recording, to be written out of the engine's
    /// thread; it stays kept until discarded or replaced by a new one.
    /// Answers [`ErrorCode::RecordingUnavailable`] when there is none.
    TakeRecording(Reply<Result<Arc<RecordedAudio>, ErrorCode>>),
    /// Drops the stopped recording.
    DiscardRecording,
    /// Drops the stopped recording only if it is still `recording` (the one
    /// lent by [`EngineCommand::TakeRecording`] and just saved), not a newer
    /// one: checked and dropped in one step.
    DiscardRecordingIf(Arc<RecordedAudio>),
    /// The application starts (`true`) or ends (`false`) writing the
    /// recording to a file; published with the recording, so the
    /// interface can wait for it.
    SetRecordingSaving(bool),
    /// Accounts for a typed text the application had translated with the
    /// `paid` key or the free one; this works while translation is off too.
    AddTextUsage {
        /// Tokens the service counted.
        tokens: TokenUsage,
        /// Whether they were used with the paid key: only then do they cost.
        paid: bool,
    },
    /// Stops every stream and session before the application exits.
    Shutdown,
}
