import type { Assembly } from "../ipc/types";
import type { LaneInput } from "../lib/laneView";
import { snapshot } from "./snapshot";

/** Voice lane of a call: cable, continuous, original passing. */
export const VOICE = {
  output: { kind: "cable" },
  playback: "continuous",
  original: "pass",
  micClosing: "never",
  alwaysOn: false,
} as const;

export const CALL_BOTH: Assembly = { voice: VOICE, listen: { app: null, voiceOver: true } };
export const CALL_MINE: Assembly = { voice: VOICE, listen: null };
export const CALL_OTHER: Assembly = { voice: null, listen: { app: "meet", voiceOver: true } };
export const LISTEN_ONLY: Assembly = { voice: null, listen: { app: null, voiceOver: true } };

/** Lane input of a ready engine (key stored, languages chosen, translation off). */
export function laneInput(change: (i: LaneInput) => void = () => {}): LaneInput {
  const s = snapshot();
  const i: LaneInput = {
    translationEnabled: false,
    apiKeyPresent: true,
    hasLanguages: true,
    appCaptureSupported: true,
    outbound: s.outbound,
    inbound: s.inbound,
  };
  change(i);
  return i;
}
