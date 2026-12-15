import type { Assembly, DirectionSnapshot, Snapshot } from "../ipc/types";
import { type ImpossibleCause, type LiveConnection, unavailableCause, weakCause } from "./connection";
import { blockedCause, type RetryCause, retryCause } from "./viewCauses";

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
  | { kind: "live"; connection: LiveConnection; retry: RetryCause | null };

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

/** The part of `snapshot` the lanes read. */
export function laneInputOf(snapshot: Snapshot): LaneInput {
  return {
    translationEnabled: snapshot.translationEnabled,
    apiKeyPresent: snapshot.apiKeyPresent,
    hasLanguages: snapshot.settings.languages !== null,
    appCaptureSupported: snapshot.devices.appCaptureSupported,
    outbound: snapshot.outbound,
    inbound: snapshot.inbound,
  };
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

  // On without an application: the engine does not run this lane.
  if (lane === "listen" && !listen?.app) return { kind: "needsApp" };
  const direction = lane === "voice" ? input.outbound : input.inbound;
  if (direction.connection.quality === "unavailable") {
    return { kind: "impossible", cause: unavailableCause(direction.connection.cause), on: true };
  }
  const state = direction.state;
  if (state.name === "blocked") {
    return { kind: "impossible", cause: blockedCause(state.blockCause), on: true };
  }
  const weak = direction.connection.quality === "weak" ? weakCause(direction.connection.cause) : null;
  if (state.name === "off" || state.name === "connecting" || state.name === "backoff") {
    const retry = state.name === "backoff" ? retryCause(direction.lastError) : null;
    // While the voice waits for a session, the original voice may play.
    const original = lane === "voice" && direction.output === "original";
    return { kind: "live", connection: original ? "original" : (weak ?? "connecting"), retry };
  }
  return { kind: "live", connection: weak ?? "ok", retry: null };
}
