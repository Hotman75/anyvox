import type { Snapshot } from "../ipc/types";
import { translates } from "./callScope";

/** Why the other person's voice cannot be translated, when it should be. */
export type InboundIssue =
  /** Windows cannot capture a single application's sound. */
  | "unsupported"
  /** No call application chosen yet. */
  | "noApp";

/**
 * What stops the inbound direction, or `null` when the call scope leaves
 * it out or it is ready to translate (an application is chosen).
 */
export function inboundIssue(snapshot: Snapshot): InboundIssue | null {
  if (!translates(snapshot.settings.callScope, "theirs")) return null;
  if (!snapshot.devices.appCaptureSupported) return "unsupported";
  if (snapshot.settings.callApp === null) return "noApp";
  return null;
}

/** Whether the inbound direction can play the other person, translated. */
export function inboundReady(snapshot: Snapshot): boolean {
  return translates(snapshot.settings.callScope, "theirs") && inboundIssue(snapshot) === null;
}
