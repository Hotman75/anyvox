import type { Assembly } from "../ipc/assemblyTypes";
import type { DirectionSnapshot } from "../ipc/types";
import { blockedCause, type RetryCause } from "./callView";
import { type ImpossibleCause, unavailableCause } from "./connection";

/** The two chains of the engine. */
export type Lane = "voice" | "listen";

/** What a lane shows. */
export type LaneView =
  /** The mode does not run this lane. */
  | { kind: "absent" }
  | { kind: "needsLanguages" }
  | { kind: "needsApp" }
  /** Windows cannot capture a single application's sound. */
  | { kind: "unsupported" }
  | { kind: "off" }
  | { kind: "impossible"; cause: ImpossibleCause; on: boolean }
  | { kind: "live"; connection: "ok" | "connecting" | "weak"; retry: RetryCause | null };

/** The part of the engine state a lane reads. */
export interface LaneInput {
  translationEnabled: boolean;
  apiKeyPresent: boolean;
  hasLanguages: boolean;
  appCaptureSupported: boolean;
  /** The voice lane runs on the outbound direction, the listen lane on the inbound one. */
  outbound: DirectionSnapshot;
  inbound: DirectionSnapshot;
}

function retryCause(code: string | null): RetryCause | null {
  if (code === "network") return "internet";
  if (code === "protocol") return "google";
  return null;
}

/** Maps one lane of `assembly` and the engine's state to what it shows. */
export function laneView(lane: Lane, assembly: Assembly, input: LaneInput): LaneView {
  const setup = assembly[lane];
  if (!setup) return { kind: "absent" };
  const listen = lane === "listen" ? assembly.listen : undefined;
  if (lane === "listen" && !input.appCaptureSupported) return { kind: "unsupported" };

  if (!input.translationEnabled) {
    if (!input.apiKeyPresent) return { kind: "impossible", cause: "noKey", on: false };
    if (!input.hasLanguages) return { kind: "needsLanguages" };
    if (lane === "listen" && !listen?.app) return { kind: "needsApp" };
    return { kind: "off" };
  }

  const direction = lane === "voice" ? input.outbound : input.inbound;
  if (direction.connection.quality === "unavailable") {
    return { kind: "impossible", cause: unavailableCause(direction.connection.cause), on: true };
  }
  const state = direction.state;
  if (state.name === "blocked") {
    return { kind: "impossible", cause: blockedCause(state.blockCause), on: true };
  }
  const weak = direction.connection.quality === "weak";
  if (state.name === "off" || state.name === "connecting" || state.name === "backoff") {
    const retry = state.name === "backoff" ? retryCause(direction.lastError) : null;
    // While the voice waits for a session, the original voice plays: weak.
    const original = lane === "voice" && direction.output === "original";
    return { kind: "live", connection: weak || original ? "weak" : "connecting", retry };
  }
  return { kind: "live", connection: weak ? "weak" : "ok", retry: null };
}
