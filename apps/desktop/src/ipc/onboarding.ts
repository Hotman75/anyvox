import { invoke } from "@tauri-apps/api/core";

/**
 * Why the walkthrough is not finished: never finished (or interrupted by a
 * restart), put off with "Later" during this run, or asked again from the
 * settings.
 */
export type OnboardingEntry = "unfinished" | "postponed" | "replayed";

export const onboardingEntry = () => invoke<OnboardingEntry>("onboarding_entry");
/** "Later": holds until the app stops. */
export const postponeOnboarding = () => invoke<void>("postpone_onboarding");
