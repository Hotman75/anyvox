import type { Levels } from "../../ipc/types";
import type { WaveVariant } from "./palette";

/**
 * Peak that feeds each voice: "I speak" is the microphone entering the
 * outbound direction; "I listen" is the louder of the call application's
 * sound entering the inbound direction (the other person speaking) and the
 * translation it plays, so the wave moves as soon as the other speaks.
 */
export function peakFor(levels: Levels, variant: WaveVariant): number {
  if (variant === "speak") return levels.outbound.inputPeak;
  return Math.max(levels.inbound.inputPeak, levels.inbound.outputPeak);
}
