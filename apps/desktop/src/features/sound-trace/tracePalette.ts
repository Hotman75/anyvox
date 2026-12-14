// Colours of the sound traces: the waves' palette of each direction (theme
// CSS variables, light and dark, see speak-wave/palette.ts) and the theme's
// warning colour for the translation gaps.

import type { Direction } from "../../ipc/types";
import { readPalette } from "../speak-wave/palette";

export interface TracePalette {
  /** Original sent: crest (behind) and RMS body. */
  originalCrest: string;
  originalBody: string;
  /** Translation played: crest (behind) and RMS body. */
  playedCrest: string;
  playedBody: string;
  /** Sound captured but not sent, and the rest lines. */
  ghost: string;
  /** Translation gap: column and mark. */
  gapSoft: string;
  gapMark: string;
}

/** Dark theme values, used if a variable is missing (canvas refuses ""). */
const GAP_FALLBACK = { soft: "rgba(255, 180, 48, 0.16)", mark: "#ffd45c" };

/** Palette of `direction` as the element's current theme defines it. */
export function readTracePalette(element: Element, direction: Direction): TracePalette {
  const wave = readPalette(element, direction === "outbound" ? "speak" : "listen");
  const style = getComputedStyle(element);
  const read = (name: string, otherwise: string) =>
    style.getPropertyValue(name).trim() || otherwise;
  return {
    originalCrest: wave.halo,
    originalBody: wave.tail,
    playedCrest: wave.echo,
    playedBody: wave.core,
    ghost: wave.rest,
    gapSoft: read("--warn-soft", GAP_FALLBACK.soft),
    gapMark: read("--warn", GAP_FALLBACK.mark),
  };
}
