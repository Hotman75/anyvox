import type { CallScope, Direction, LanguagePair, Mode } from "../../../ipc/types";
import { languageBadge } from "../../../lib/languages";

/**
 * The one way the arrow of the compact bubble tells; `null` for both. In a
 * call, it is who is translated: the arrow takes the place of the words.
 */
export function shownWay(direction: Direction | null, scope: CallScope): Direction | null {
  if (direction) return direction;
  if (scope === "both") return null;
  return scope === "other" ? "inbound" : "outbound";
}

/**
 * Short codes of the two languages. Two variants of one language (`pt-BR`
 * and `pt-PT`) are written in full, or both sides would read the same.
 */
export function pairBadges(pair: Partial<LanguagePair>): Partial<LanguagePair> {
  const { mine, theirs } = pair;
  const alike =
    mine !== undefined &&
    theirs !== undefined &&
    mine !== theirs &&
    languageBadge(mine) === languageBadge(theirs);
  const badge = (code: string | undefined) => {
    if (code === undefined) return undefined;
    return alike ? code.toUpperCase() : languageBadge(code);
  };
  return { mine: badge(mine), theirs: badge(theirs) };
}

/** Mode a press chooses, from `mode`. */
export function nextMode(mode: Mode): Exclude<Mode, "tryVoice"> {
  switch (mode) {
    case "call":
      return "listen";
    case "listen":
      return "speak";
    default:
      return "call";
  }
}

const NEXT_SCOPE: Record<CallScope, CallScope> = { other: "mine", mine: "both", both: "other" };

/**
 * Who a press translates next in a call, from `scope`; `null` if there is no
 * other choice (Windows cannot capture the other side: my voice only).
 */
export function nextScope(scope: CallScope, appCapture: boolean): CallScope | null {
  if (appCapture) return NEXT_SCOPE[scope];
  return scope === "mine" ? null : "mine";
}
