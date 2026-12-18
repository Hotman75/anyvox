import type { Mode, Snapshot } from "../ipc/types";

/** Whether `mode` translates other people for the user: a voice each makes sense. */
export function hearsOthers(snapshot: Snapshot, mode: Mode): boolean {
  if (!snapshot.devices.appCaptureSupported) return false;
  return mode === "listen" || (mode === "call" && snapshot.settings.callScope !== "mine");
}
