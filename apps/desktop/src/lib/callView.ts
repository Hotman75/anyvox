import type { BlockCause, ErrorCode, Snapshot } from "../ipc/types";
import { translates } from "./callScope";
import { type ImpossibleCause, unavailableCause, worstConnection } from "./connection";

export type { ImpossibleCause } from "./connection";

/** Why the connection is being retried, when the engine said so. */
export type RetryCause = "internet" | "google";

/**
 * What the main window shows, derived from the outbound direction, plus the
 * connection quality of both directions.
 */
export type CallView =
  | { kind: "needsLanguages" }
  | { kind: "off" }
  /** Translation is on but the outbound direction is switched off (Audio). */
  | { kind: "outboundOff" }
  | { kind: "impossible"; cause: ImpossibleCause; on: boolean }
  | { kind: "live"; connection: "ok" | "connecting" | "weak"; retry: RetryCause | null };

/**
 * `configuration` only says the service refused the session's settings;
 * nothing tells which one, so the text stays generic.
 */
const BLOCK_CAUSES: Record<BlockCause, ImpossibleCause> = {
  keyMissing: "noKey",
  keyRejected: "key",
  quota: "quota",
  budget: "budget",
  configuration: "settings",
};

/** Cause shown for a blocked session (`settings` when the engine gave none). */
export function blockedCause(cause: BlockCause | null): ImpossibleCause {
  return cause ? BLOCK_CAUSES[cause] : "settings";
}

/** Error codes each cause already tells, so they are not shown twice. */
const CAUSE_CODES: Record<ImpossibleCause, ErrorCode[]> = {
  noKey: ["api_key_missing"],
  key: ["api_key_rejected"],
  quota: ["quota_exceeded"],
  budget: ["budget_reached"],
  settings: ["configuration_rejected"],
  internet: ["network"],
  service: ["network", "protocol"],
  region: ["configuration_rejected"],
  language: ["configuration_rejected"],
};

const RETRY_CODES: Record<RetryCause, ErrorCode> = {
  internet: "network",
  google: "protocol",
};

/**
 * Maps the engine's state to a view. The quality comes from the engine
 * (`connection` of each direction): "unavailable" shows the cause, "weak"
 * keeps translating with a warning. "Weak" also covers the wait for a
 * session while the original voice is played (see the core's output route).
 */
export function callView(snapshot: Snapshot): CallView {
  const outbound = snapshot.outbound;
  if (!snapshot.translationEnabled) {
    if (!snapshot.apiKeyPresent) return { kind: "impossible", cause: "noKey", on: false };
    if (!snapshot.settings.languages) return { kind: "needsLanguages" };
    return { kind: "off" };
  }
  const link = worstConnection(snapshot);
  if (link.quality === "unavailable") {
    return { kind: "impossible", cause: unavailableCause(link.cause), on: true };
  }
  const state = outbound.state;
  if (state.name === "off") {
    // Off while translation is on: the direction is excluded, or about to
    // start; never "live".
    if (!translates(snapshot.settings.callScope, "mine")) return { kind: "outboundOff" };
    return { kind: "live", connection: "connecting", retry: null };
  }
  if (state.name === "blocked") {
    return { kind: "impossible", cause: blockedCause(state.blockCause), on: true };
  }
  if (state.name === "connecting" || state.name === "backoff") {
    const retry = state.name === "backoff" ? retryCause(outbound.lastError) : null;
    const connection =
      outbound.output === "original" || link.quality === "weak" ? "weak" : "connecting";
    return { kind: "live", connection, retry };
  }
  return { kind: "live", connection: link.quality === "weak" ? "weak" : "ok", retry: null };
}

/** Whether the card of `cause` already tells what `code` says. */
export function causeShowsError(cause: ImpossibleCause, code: ErrorCode): boolean {
  return CAUSE_CODES[cause].includes(code);
}

/** Whether `view` already tells what `code` says (card or retry line). */
export function viewShowsError(view: CallView, code: ErrorCode): boolean {
  if (view.kind === "impossible") return causeShowsError(view.cause, code);
  if (view.kind === "live" && view.retry) return RETRY_CODES[view.retry] === code;
  return false;
}

function retryCause(code: string | null): RetryCause | null {
  if (code === "network") return "internet";
  if (code === "protocol") return "google";
  return null;
}
