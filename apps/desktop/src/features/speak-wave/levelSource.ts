import type { Levels } from "../../ipc/types";
import type { WaveVariant } from "./palette";

/**
 * Peak that feeds each voice: "I speak" is the microphone entering the
 * outbound direction; "I listen" is the translation played by the inbound
 * direction (0 until the engine measures it).
 */
export function peakFor(levels: Levels, variant: WaveVariant): number {
  return variant === "speak" ? levels.outbound.inputPeak : levels.inbound.outputPeak;
}
