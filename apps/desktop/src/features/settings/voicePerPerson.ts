import type { People, SeparationSetup, Snapshot } from "../../ipc/types";

/** "One voice per person" as the settings, the first use and the main window show it. */
export interface VoicePerPersonView {
  state: People;
  /** Chosen, whether it can work or not. */
  on: boolean;
  setup: SeparationSetup | null;
  /** Size of the files to download first; `null`: nothing to download. */
  bytes: number | null;
  /** It can be turned on, now or once downloaded. */
  offered: boolean;
}

export function voicePerPersonView(
  snapshot: Snapshot,
  setup: SeparationSetup | null,
): VoicePerPersonView {
  const state = snapshot.people;
  const { available, fallback } = state;
  // Files there but unusable (changed, cut) can be downloaded again.
  const bytes = available && fallback !== "unavailable" ? null : (setup?.downloadBytes ?? null);
  return {
    state,
    on: snapshot.settings.voicePerPerson,
    setup,
    bytes,
    offered: available || bytes !== null,
  };
}

/** Size told to people: megabytes, whole. */
export const megabytes = (bytes: number) => Math.round(bytes / 1_000_000);
