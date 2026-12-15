// Colours of the glass threads: those of the waves for the translation, and
// a clear neutral glass for the original (theme CSS variables, tokens.css).

import type { Direction } from "../../ipc/types";
import { readPalette } from "../speak-wave/palette";

/** One colour of glass along a thread: centre, body and ends. */
export interface Glass {
  core: string;
  bright: string;
  tail: string;
}

export interface ThreadPalette {
  /** Sound heard, before translation. */
  original: Glass;
  /** Translation played. */
  translation: Glass;
  rest: string;
}

/** Dark theme values, used if a variable is missing (canvas refuses ""). */
const ORIGINAL: Glass = { core: "#cedcf5", bright: "#ffffff", tail: "#96acd2" };

/** Palette of `direction` as the element's current theme defines it. */
export function readThreadPalette(element: Element, direction: Direction): ThreadPalette {
  const { core, bright, tail, rest } = readPalette(
    element,
    direction === "outbound" ? "speak" : "listen",
  );
  const style = getComputedStyle(element);
  const read = (name: string, otherwise: string) =>
    style.getPropertyValue(name).trim() || otherwise;
  return {
    original: {
      core: read("--wave-original-core", ORIGINAL.core),
      bright: read("--wave-original-bright", ORIGINAL.bright),
      tail: read("--wave-original-tail", ORIGINAL.tail),
    },
    translation: { core, bright, tail },
    rest,
  };
}
