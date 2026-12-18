import type { OnboardingEntry } from "../../ipc/onboarding";
import type { Snapshot } from "../../ipc/types";

/**
 * Whether the walkthrough may be left for later ("Later"). Only without a
 * key: with one, translation could start before the consent is given.
 */
export function canPostpone(snapshot: Snapshot): boolean {
  return !snapshot.apiKeyPresent;
}

/**
 * Step to open on. Asked again: from the start. Everything given already
 * (the PC restarted to install the cable): the calls. After "Later": the
 * first step still to do.
 */
export function entryStep(entry: OnboardingEntry, snapshot: Snapshot): 0 | 1 | 2 | 5 {
  const { languages, consentAccepted } = snapshot.settings;
  if (entry === "replayed") return 0;
  if (snapshot.apiKeyPresent && consentAccepted && languages) return 5;
  if (entry === "postponed") return languages ? 2 : 1;
  return 0;
}
