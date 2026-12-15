// Colours of the waves, read from the theme's CSS variables (tokens.css),
// so the light and dark themes stay in the stylesheet.

export type WaveVariant = "speak" | "listen";

export interface WavePalette {
  /** Main colour of the line. */
  core: string;
  /** Brightest part of the line (crest). */
  bright: string;
  /** Ends of the line. */
  tail: string;
  /** Wide glow drawn under the line. */
  halo: string;
  /** Secondary line (ghost harmonic, or lower edge of the ribbon). */
  echo: string;
  /** Rest line, at the edges and in the centre when active. */
  rest: string;
  restMid: string;
  /** Ribbon fill ("I listen"): centre and crests. */
  veilMid: string;
  veilEdge: string;
}

const PREFIX: Record<WaveVariant, string> = { speak: "--wave-parle", listen: "--wave-ecoute" };

/** Dark theme values, used if a variable is missing (canvas refuses ""). */
const FALLBACK: Record<WaveVariant, WavePalette> = {
  speak: {
    core: "#60cdff",
    bright: "#d0f1ff",
    tail: "#2596e8",
    halo: "rgba(96, 205, 255, 0.18)",
    echo: "rgba(155, 228, 255, 0.34)",
    rest: "rgba(255, 255, 255, 0.16)",
    restMid: "rgba(96, 205, 255, 0.28)",
    veilMid: "rgba(96, 205, 255, 0.22)",
    veilEdge: "rgba(96, 205, 255, 0)",
  },
  listen: {
    core: "#c3b1ff",
    bright: "#f4eeff",
    tail: "#8f75f5",
    halo: "rgba(182, 160, 255, 0.2)",
    echo: "rgba(210, 196, 255, 0.32)",
    rest: "rgba(255, 255, 255, 0.16)",
    restMid: "rgba(210, 196, 255, 0.26)",
    veilMid: "rgba(182, 160, 255, 0.4)",
    veilEdge: "rgba(143, 117, 245, 0)",
  },
};

/** Palette of `variant` as the element's current theme defines it. */
export function readPalette(element: Element, variant: WaveVariant): WavePalette {
  const style = getComputedStyle(element);
  const fallback = FALLBACK[variant];
  const read = (name: string, otherwise: string) =>
    style.getPropertyValue(name).trim() || otherwise;
  const p = PREFIX[variant];
  return {
    core: read(`${p}-core`, fallback.core),
    bright: read(`${p}-bright`, fallback.bright),
    tail: read(`${p}-tail`, fallback.tail),
    halo: read(`${p}-halo`, fallback.halo),
    echo: read(`${p}-echo`, fallback.echo),
    rest: read("--wave-rest", fallback.rest),
    restMid: read(`${p}-rest-mid`, fallback.restMid),
    veilMid: read(`${p}-veil-mid`, fallback.veilMid),
    veilEdge: read(`${p}-veil-edge`, fallback.veilEdge),
  };
}
