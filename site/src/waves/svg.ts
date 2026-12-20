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

export function waveSvg(name: WaveName): string {
  const preset = WAVES[name];
  const { width, height } = preset;
  const lines = Array.from({ length: preset.lines }, (_, line) => {
    const thickness = line === 0 ? preset.lead : 1.2;
    return `<path d="${linePath(preset, line)}" stroke-width="${thickness}" opacity="${lineOpacity(preset, line)}" vector-effect="non-scaling-stroke"/>`;
  });
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" preserveAspectRatio="none">` +
    `<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" x2="${width}" y1="0" y2="0">${stops(preset)}</linearGradient>` +
    `<g fill="none" stroke="url(#g)">${lines.join("")}</g></svg>`
  );
}

/** File name with a fingerprint, so that browsers can keep it forever. */
export function waveFile(name: WaveName): string {
  const hash = createHash("sha256").update(waveSvg(name)).digest("hex").slice(0, 8);
  return `${name}.${hash}`;
}
