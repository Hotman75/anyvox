import type { Direction, LanguagePair, Snapshot } from "../ipc/types";

/** Speech going one way that comes back untranslated. */
export interface UntranslatedWay {
  direction: Direction;
  /** The language translated into: the speech seems to be in it already. */
  language: string;
}

export interface UntranslatedView {
  ways: UntranslatedWay[];
  /**
   * The pair the other way round, when that would help: not while a lane
   * of the mode is translated properly (in a call, the other person may
   * just be speaking my language).
   */
  swapped: LanguagePair | null;
}

/**
 * What goes untranslated now, `null` when nothing does. Same language on
 * both sides is told on its own (`SameLanguageNote`).
 */
export function untranslatedView(snapshot: Snapshot): UntranslatedView | null {
  const pair = snapshot.settings.languages;
  if (!snapshot.translationEnabled || !pair || pair.mine === pair.theirs) return null;
  const { voice, listen } = snapshot.assembly;
  const ways: UntranslatedWay[] = [];
  if (voice && snapshot.outbound.untranslated) {
    ways.push({ direction: "outbound", language: pair.theirs });
  }
  if (listen && snapshot.inbound.untranslated) {
    ways.push({ direction: "inbound", language: pair.mine });
  }
  if (ways.length === 0) return null;
  const translated =
    (voice !== null && !snapshot.outbound.untranslated) ||
    (listen !== null && listen.app !== null && !snapshot.inbound.untranslated);
  return { ways, swapped: translated ? null : { mine: pair.theirs, theirs: pair.mine } };
}
