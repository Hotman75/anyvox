import type { Snapshot } from "../ipc/types";
import { blockedCause } from "./callView";
import { type ImpossibleCause, unavailableCause } from "./connection";

/**
 * What the "listen" window shows, derived from the inbound direction (the
 * one that translates the chosen application into the headphones).
 */
export type ListenView =
  /** Windows cannot capture a single application's sound. */
  | { kind: "unsupported" }
  | { kind: "impossible"; cause: ImpossibleCause; on: boolean }
  | { kind: "needsLanguages" }
  | { kind: "needsApp" }
  | { kind: "off" }
  | { kind: "live"; connection: "ok" | "connecting" | "weak" };

/** Maps the engine's state to the "listen" window's view. */
export function listenView(snapshot: Snapshot): ListenView {
  if (!snapshot.devices.appCaptureSupported) return { kind: "unsupported" };
  const inbound = snapshot.inbound;
  if (!snapshot.translationEnabled) {
    if (!snapshot.apiKeyPresent) return { kind: "impossible", cause: "noKey", on: false };
    if (!snapshot.settings.languages) return { kind: "needsLanguages" };
    if (!snapshot.settings.listenApp) return { kind: "needsApp" };
    return { kind: "off" };
  }
  if (inbound.connection.quality === "unavailable") {
    return { kind: "impossible", cause: unavailableCause(inbound.connection.cause), on: true };
  }
  const state = inbound.state;
  if (state.name === "blocked") {
    return { kind: "impossible", cause: blockedCause(state.blockCause), on: true };
  }
  const weak = inbound.connection.quality === "weak";
  if (state.name === "off" || state.name === "connecting" || state.name === "backoff") {
    return { kind: "live", connection: weak ? "weak" : "connecting" };
  }
  return { kind: "live", connection: weak ? "weak" : "ok" };
}
