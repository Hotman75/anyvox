import type { Separation, SeparationSetup, Snapshot, VoiceOption } from "../../ipc/types";

/** An option as the settings and the first use show it. */
export interface VoiceOptionView {
  option: VoiceOption;
  state: Separation;
  /** Chosen, whether it can work or not. */
  on: boolean;
  setup: SeparationSetup | null;
  /** Size of the files to download first; `null`: nothing to download. */
  bytes: number | null;
  /** It can be turned on, now or once downloaded. */
  offered: boolean;
}

export function voiceOptionView(
  option: VoiceOption,
  snapshot: Snapshot,
  setup: SeparationSetup | null,
): VoiceOptionView {
  const { settings } = snapshot;
  const perPerson = option === "voicePerPerson";
  const state = perPerson ? snapshot.people : snapshot.separation;
  const { available, fallback } = state;
  // Files there but unusable (changed, cut) can be downloaded again.
  const bytes = available && fallback !== "unavailable" ? null : (setup?.downloadBytes ?? null);
  return {
    option,
    state,
    on: perPerson ? settings.voicePerPerson : settings.separateVoices,
    setup,
    bytes,
    offered: available || bytes !== null,
  };
}

/** Size told to people: megabytes, whole. */
export const megabytes = (bytes: number) => Math.round(bytes / 1_000_000);
