import { invoke } from "@tauri-apps/api/core";
import type { LanguagePair, Theme, Voice } from "./types";

export const setLanguages = (languages: LanguagePair) => invoke<void>("set_languages", { languages });
export const setVoice = (voice: Voice) => invoke<void>("set_voice", { voice });
export const setMonthlyCap = (capUsdMicros: number | null) =>
  invoke<void>("set_monthly_cap", { capUsdMicros });
export const setCurrency = (currency: string | null) => invoke<void>("set_currency", { currency });
export const setUiLanguage = (language: string | null) =>
  invoke<void>("set_ui_language", { language });
export const setPillVisible = (visible: boolean) => invoke<void>("set_pill_visible", { visible });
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
