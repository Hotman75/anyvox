import type { CallScope } from "../ipc/types";

/** One side of a call. */
export type CallSide = "mine" | "theirs";

/** Whether a call with `scope` translates `side`. */
export function translates(scope: CallScope, side: CallSide): boolean {
  return side === "mine" ? scope !== "other" : scope !== "mine";
}

/**
 * The scope once `side` is switched `on` or off; `null` when it would
 * translate neither side (a call always translates at least one).
 */
export function scopeWith(scope: CallScope, side: CallSide, on: boolean): CallScope | null {
  const mine = side === "mine" ? on : translates(scope, "mine");
  const theirs = side === "theirs" ? on : translates(scope, "theirs");
  if (mine && theirs) return "both";
  if (mine) return "mine";
  if (theirs) return "other";
  return null;
}
