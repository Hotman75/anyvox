import { invoke } from "@tauri-apps/api/core";
import { nextRequest } from "./requests";
import type {
  BubbleStyle,
  CloseAction,
  Direction,
  ErrorCode,
  LanguagePair,
  StartMode,
  Theme,
  Voice,
} from "./types";

export const setLanguages = (languages: LanguagePair) => invoke<void>("set_languages", { languages });
/**
 * Changes the voice of a direction: `outbound` (by default) is what the
 * other side hears, `inbound` what the user hears. The latest call of each
 * direction wins.
 */
export const setVoice = (voice: Voice, direction: Direction = "outbound") =>
  invoke<void>("set_voice", { request: nextRequest(), voice, direction });
/** Monthly spending threshold; `null`: none. */
export const setMonthlyCap = (capUsdMicros: number | null) =>
  invoke<void>("set_monthly_cap", { capUsdMicros });
/** Daily spending threshold; `null`: none. */
export const setDailyCap = (capUsdMicros: number | null) =>
  invoke<void>("set_daily_cap", { capUsdMicros });
/** Whether reaching the monthly threshold stops translation. */
export const setStopAtCap = (enabled: boolean) => invoke<void>("set_stop_at_cap", { enabled });
/** Whether a threshold reached shows a notification. */
export const setNotifySpending = (enabled: boolean) =>
  invoke<void>("set_notify_spending", { enabled });
/** Whether newer versions are looked for, at start then daily. */
export const setCheckUpdates = (enabled: boolean) =>
  invoke<void>("set_check_updates", { enabled });
/** Closes the message telling that the saved usage was reset. */
export const dismissUsageReset = () => invoke<void>("dismiss_usage_reset");
export const setCurrency = (currency: string | null) => invoke<void>("set_currency", { currency });
export const setUiLanguage = (language: string | null) =>
  invoke<void>("set_ui_language", { language });
export const setPillVisible = (visible: boolean) => invoke<void>("set_pill_visible", { visible });
/** Replaces the favourite languages, in the user's order (repeats dropped). */
export const setFavoriteLanguages = (codes: string[]): Promise<void> =>
  invoke<void>("set_favorite_languages", { codes });
/** Replaces the favourite voices, in the user's order (repeats dropped). */
export const setFavoriteVoices = (names: string[]): Promise<void> =>
  invoke<void>("set_favorite_voices", { names });
/** Chooses what closing the main window does. */
export const setCloseAction = (action: CloseAction): Promise<void> =>
  invoke<void>("set_close_action", { action });
/** Chooses how much the floating bubble shows. */
export const setBubbleStyle = (style: BubbleStyle) => invoke<void>("set_bubble_style", { style });
/** Chooses the mode the application starts in. */
export const setStartMode = (mode: StartMode) => invoke<void>("set_start_mode", { mode });
/** Changes the global shortcut (`Ctrl+Alt+T`); `null`: none. */
export const setToggleShortcut = (shortcut: string | null) =>
  invoke<void>("set_toggle_shortcut", { shortcut });
/** Why the saved shortcut does not work; `null` when it does. */
export const toggleShortcutProblem = () => invoke<ErrorCode | null>("toggle_shortcut_problem");
/** Changes the global shortcut that pauses or resumes translation; `null`: none. */
export const setPauseShortcut = (shortcut: string | null) =>
  invoke<void>("set_pause_shortcut", { shortcut });
/** Why the saved pause shortcut does not work; `null` when it does. */
export const pauseShortcutProblem = () => invoke<ErrorCode | null>("pause_shortcut_problem");
/** Shortcut opening the typed translation; `null`: none. */
export const setTypedShortcut = (shortcut: string | null) =>
  invoke<void>("set_typed_shortcut", { shortcut });
/** Why the saved typed translation shortcut does not work; `null` when it does. */
export const typedShortcutProblem = () => invoke<ErrorCode | null>("typed_shortcut_problem");
/**
 * Releases every global shortcut while a new one is being pressed, or takes
 * them back.
 */
export const suspendToggleShortcut = (suspended: boolean) =>
  invoke<void>("suspend_toggle_shortcut", { suspended });
export const setSpeakerMode = (enabled: boolean) => invoke<void>("set_speaker_mode", { enabled });
export const setTranslationVolume = (percent: number) =>
  invoke<void>("set_translation_volume", { percent });
export const setTheme = (theme: Theme) => invoke<void>("set_theme", { theme });
export const setHearOwnTranslation = (enabled: boolean) =>
  invoke<void>("set_hear_own_translation", { enabled });
/** `false` shows the first-use walkthrough again in the main window. */
export const setOnboardingDone = (done: boolean) => invoke<void>("set_onboarding_done", { done });
export const setConsentAccepted = (accepted: boolean) =>
  invoke<void>("set_consent_accepted", { accepted });
