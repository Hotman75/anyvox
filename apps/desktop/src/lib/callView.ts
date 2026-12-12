import type { BlockCause, ErrorCode, Snapshot } from "../ipc/types";

/** Why translation cannot run; each has its own text and action. */
export type ImpossibleCause = "noKey" | "key" | "quota" | "budget" | "settings";

/** Why the connection is being retried, when the engine said so. */
export type RetryCause = "internet" | "google";

/** What the main window shows, derived from the outbound direction only. */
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
};

const RETRY_CODES: Record<RetryCause, ErrorCode> = {
  internet: "network",
  google: "protocol",
};

/**
 * Maps the engine's state to a view. No quality is measured here: "weak"
 * only means the engine is waiting for a session and already plays the
 * original voice (see the core's output route).
 */
export function callView(snapshot: Snapshot): CallView {
  const outbound = snapshot.outbound;
  if (!snapshot.translationEnabled) {
    if (!snapshot.apiKeyPresent) return { kind: "impossible", cause: "noKey", on: false };
    if (!snapshot.settings.languages) return { kind: "needsLanguages" };
    return { kind: "off" };
  }
  const state = outbound.state;
  if (state.name === "off") {
    // Off while translation is on: the direction is excluded, or about to
    // start; never "live".
    if (!snapshot.settings.outboundEnabled) return { kind: "outboundOff" };
    return { kind: "live", connection: "connecting", retry: null };
  }
  if (state.name === "blocked") {
    return { kind: "impossible", cause: blockedCause(state.blockCause), on: true };
  }
  if (state.name === "connecting" || state.name === "backoff") {
    const retry = state.name === "backoff" ? retryCause(outbound.lastError) : null;
    const connection = outbound.output === "original" ? "weak" : "connecting";
    return { kind: "live", connection, retry };
  }
  return { kind: "live", connection: "ok", retry: null };
}

/** Whether `view` already tells what `code` says (card or retry line). */
export function viewShowsError(view: CallView, code: ErrorCode): boolean {
  if (view.kind === "impossible") return CAUSE_CODES[view.cause].includes(code);
  if (view.kind === "live" && view.retry) return RETRY_CODES[view.retry] === code;
  return false;
}

function retryCause(code: string | null): RetryCause | null {
  if (code === "network") return "internet";
  if (code === "protocol") return "google";
  return null;
}
