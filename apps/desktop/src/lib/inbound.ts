import type { Snapshot } from "../ipc/types";

/** Why the other person's voice cannot be translated, when it should be. */
export type InboundIssue =
  /** Windows cannot capture a single application's sound. */
  | "unsupported"
  /** No call application chosen yet. */
  | "noApp";

/**
 * What stops the inbound direction, or `null` when it is switched off in
 * the settings or ready to translate (an application is chosen).
 */
export function inboundIssue(snapshot: Snapshot): InboundIssue | null {
  if (!snapshot.settings.inboundEnabled) return null;
  if (!snapshot.devices.appCaptureSupported) return "unsupported";
  if (snapshot.settings.callApp === null) return "noApp";
  return null;
}

/** Whether the inbound direction can play the other person, translated. */
export function inboundReady(snapshot: Snapshot): boolean {
  return snapshot.settings.inboundEnabled && inboundIssue(snapshot) === null;
}
