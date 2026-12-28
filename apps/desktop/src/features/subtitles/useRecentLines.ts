import { useEffect, useRef, useState } from "react";
import type { TextLine } from "../../ipc/types";
import { clearAll, type Cleared, recentLines } from "./recentLines";

/** Silence after which the text goes away (milliseconds). */
export const CLEAR_AFTER_MS = 4_000;

const NOTHING: Cleared = new Map();

/** Last lines said, cleared once nothing new has come for a while. */
export function useRecentLines(lines: readonly TextLine[]): TextLine[] {
  // Changes with each word of either side: both write at the same time.
  const said = lines.map((l) => `${l.id}:${l.translated.length}`).join();
  const latest = useRef(lines);
  latest.current = lines;
  const [cleared, setCleared] = useState(NOTHING);

  useEffect(() => {
    // Emptied: a new translation, whose lines count from the start.
    if (said === "") {
      setCleared(NOTHING);
      return;
    }
    const timer = setTimeout(() => setCleared(clearAll(latest.current)), CLEAR_AFTER_MS);
    return () => clearTimeout(timer);
  }, [said]);

  return recentLines(lines, cleared);
}
