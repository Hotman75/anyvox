import type { Snapshot } from "../../ipc/types";
import { useSeparationSetup } from "./useSeparationSetup";
import { type VoicePerPersonView, voicePerPersonView } from "./voicePerPerson";

/** "One voice per person" and the download of its files. */
export const useVoicePerPerson = (snapshot: Snapshot): VoicePerPersonView =>
  voicePerPersonView(snapshot, useSeparationSetup());
