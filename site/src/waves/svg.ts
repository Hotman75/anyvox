import { createHash } from "node:crypto";
import { lineOpacity, linePath } from "./path";
import { WAVES, type WaveName, type WavePreset } from "./presets";

function stops({ bleed, from, to }: WavePreset): string {
  if (bleed) {
    return `<stop offset=".3" stop-color="${from}"/><stop offset=".62" stop-color="${to}"/>`;
  }
  return (
    `<stop offset="0" stop-color="${from}" stop-opacity="0"/><stop offset=".12" stop-color="${from}"/>` +
    `<stop offset=".88" stop-color="${to}"/><stop offset="1" stop-color="${to}" stop-opacity="0"/>`
  );
}

/** Parts of a bundle that move on their own, from the leading line to the last. */
export const LAYERS = ["lead", "middle", "tail"] as const;
/** Space between two layers in the file, so that none shows in the view of another. */
const GAP = 20;
/** Thinnest line: squashed to 72 % by the animation, it stays wider than a screen pixel. */
const MIN_STROKE = 1.8;

function layer(preset: WavePreset, index: number): string {
  const { width, height, lines } = preset;
  const top = index * (height + GAP);
  const start = Math.round((index * lines) / LAYERS.length);
  const end = Math.round(((index + 1) * lines) / LAYERS.length);
  const paths = Array.from({ length: end - start }, (_, offset) => {
    const line = start + offset;
    const drawn = line === 0 ? preset.lead : 1.2;
    const thickness = Math.max(drawn, MIN_STROKE);
    // A thicker line is fainter in proportion: the bundle keeps its weight.
    const opacity = Math.round(lineOpacity(preset, line) * (drawn / thickness) * 100) / 100;
    return `<path d="${linePath(preset, line)}" stroke-width="${thickness}" opacity="${opacity}" vector-effect="non-scaling-stroke"/>`;
  });
  return (
    `<view id="${LAYERS[index]}" viewBox="0 ${top} ${width} ${height}" preserveAspectRatio="none"/>` +
    `<g transform="translate(0 ${top})">${paths.join("")}</g>`
  );
}

/** One file holds the three layers: `#lead`, `#middle` and `#tail` each show one. */
export function waveSvg(name: WaveName): string {
  const preset = WAVES[name];
  const { width, height } = preset;
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" preserveAspectRatio="none" shape-rendering="geometricPrecision">` +
    `<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" x2="${width}" y1="0" y2="0">${stops(preset)}</linearGradient>` +
    `<g fill="none" stroke="url(#g)">${LAYERS.map((_, index) => layer(preset, index)).join("")}</g></svg>`
  );
}

/** File name with a fingerprint, so that browsers can keep it forever. */
export function waveFile(name: WaveName): string {
  const hash = createHash("sha256").update(waveSvg(name)).digest("hex").slice(0, 8);
  return `${name}.${hash}`;
}
