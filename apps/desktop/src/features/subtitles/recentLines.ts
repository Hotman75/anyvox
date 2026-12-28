import type { TextLine } from "../../ipc/types";

/** Lines the band shows: the sentence being said and the one before it. */
const SHOWN = 2;

/** Lines cleared by a silence: their id, and how long they were then. */
export type Cleared = ReadonlyMap<number, number>;

/** The lines the band is about: the others', and the user's when asked for. */
export function bandLines(lines: readonly TextLine[], ownWords: boolean): TextLine[] {
  return lines.filter(
    (l) => l.translated.trim() !== "" && (ownWords || l.direction === "inbound"),
  );
}

/** Every line, as cleared now. */
export const clearAll = (lines: readonly TextLine[]): Cleared =>
  new Map(lines.map((l) => [l.id, l.translated.length]));

/** The last lines, without those cleared, unless they went on since. */
export function recentLines(lines: readonly TextLine[], cleared: Cleared): TextLine[] {
  return lines.filter((l) => l.translated.length > (cleared.get(l.id) ?? 0)).slice(-SHOWN);
}
