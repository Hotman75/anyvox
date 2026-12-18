import { setSeparateVoices, setVoicePerPerson } from "../../ipc/settings";
import type { Snapshot, VoiceOption } from "../../ipc/types";
import { useSeparationSetup } from "./useSeparationSetup";
import { voiceOptionView } from "./voiceOption";

/** Turns an option on or off; the engine turns the other one off. */
export const setVoiceOption = (option: VoiceOption, on: boolean) =>
  option === "voicePerPerson" ? setVoicePerPerson(on) : setSeparateVoices(on);

/** Both ways of telling people apart, the most useful first. */
export function useVoiceOptions(snapshot: Snapshot) {
  const perPerson = useSeparationSetup("voicePerPerson");
  const separate = useSeparationSetup("separateVoices");
  return {
    views: [
      voiceOptionView("voicePerPerson", snapshot, perPerson),
      voiceOptionView("separateVoices", snapshot, separate),
    ],
    /** What can be downloaded is known. */
    ready: perPerson !== null && separate !== null,
    /** A download is under way: only one at a time. */
    downloading: perPerson?.progress != null || separate?.progress != null,
  };
}
