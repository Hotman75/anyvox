import type { SpeakOutput, VirtualMic } from "../../ipc/types";

/** What the "Output" choice of the "speak" mode shows. */
export type SpeakOutputChoice = "cable" | "device" | "file";

/** Playback device of the virtual cable, when it is installed. */
export function cableId(virtualMic: VirtualMic): string | null {
  return virtualMic.status === "ready" ? virtualMic.renderDevice : null;
}

/**
 * The choice an output shows: the engine knows only devices and files; the
 * cable is the device of the virtual cable.
 */
export function outputChoice(output: SpeakOutput, cable: string | null): SpeakOutputChoice {
  if (output.kind === "file") return "file";
  return cable !== null && output.deviceId === cable ? "cable" : "device";
}

/**
 * The output sent for `choice`: the cable's device, the Windows default
 * for speakers, or the file. `null` when the cable is chosen but missing.
 */
export function outputFor(choice: SpeakOutputChoice, cable: string | null): SpeakOutput | null {
  if (choice === "file") return { kind: "file" };
  if (choice === "cable") return cable === null ? null : { kind: "device", deviceId: cable };
  return { kind: "device", deviceId: null };
}
