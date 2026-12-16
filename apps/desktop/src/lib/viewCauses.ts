import type { BlockCause, ErrorCode } from "../ipc/types";
import type { ImpossibleCause } from "./connection";

/** Why the connection is being retried, when the engine said so. */
export type RetryCause = "internet" | "google";

/**
 * `configuration` only says the service refused the session's settings;
 * nothing tells which one, so the text stays generic.
 */
const BLOCK_CAUSES: Record<BlockCause, ImpossibleCause> = {
  keyMissing: "noKey",
  keyRejected: "key",
  keyVerification: "verification",
  billingStopped: "billing",
  quota: "quota",
  budget: "budget",
  configuration: "settings",
};

/** Cause shown for a blocked session (`settings` when the engine gave none). */
export function blockedCause(cause: BlockCause | null): ImpossibleCause {
  return cause ? BLOCK_CAUSES[cause] : "settings";
}

/** Retry told for the last error of a session waiting to reconnect. */
export function retryCause(code: ErrorCode | null): RetryCause | null {
  if (code === "network") return "internet";
  if (code === "protocol") return "google";
  return null;
}

/** Error codes each cause already tells, so they are not shown twice. */
const CAUSE_CODES: Record<ImpossibleCause, ErrorCode[]> = {
  noKey: ["api_key_missing"],
  key: ["api_key_rejected"],
  verification: ["key_verification_required"],
  billing: ["billing_stopped"],
  quota: ["quota_exceeded"],
  budget: ["budget_reached"],
  settings: ["configuration_rejected"],
  internet: ["network"],
  service: ["network", "protocol"],
  region: ["configuration_rejected"],
  model: ["configuration_rejected"],
  language: ["configuration_rejected"],
};

const RETRY_CODES: Record<RetryCause, ErrorCode> = {
  internet: "network",
  google: "protocol",
};

/** Whether the card of `cause` already tells what `code` says. */
export function causeShowsError(cause: ImpossibleCause, code: ErrorCode): boolean {
  return CAUSE_CODES[cause].includes(code);
}

/** Whether the retry line of `retry` already tells what `code` says. */
export function retryShowsError(retry: RetryCause, code: ErrorCode): boolean {
  return RETRY_CODES[retry] === code;
}
