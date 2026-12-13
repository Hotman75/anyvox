import type { CallScope } from "../ipc/types";

/** One side of a call. */
export type CallSide = "mine" | "theirs";

/** Whether a call with `scope` translates `side`. */
export function translates(scope: CallScope, side: CallSide): boolean {
  return side === "mine" ? scope !== "other" : scope !== "mine";
}
