import type { WavePreset } from "./presets";

/** Points per line: the curves between them hide the difference with more. */
const POINTS = 48;

/** Position of a line in its bundle: 0 for the leading one, 1 for the last. */
function rank(preset: WavePreset, line: number): number {
  return preset.lines > 1 ? line / (preset.lines - 1) : 0;
}

function envelope(preset: WavePreset, u: number): number {
  if (!preset.bleed) return Math.max(0, Math.sin(Math.PI * u)) ** 1.5;
  return 0.28 + 0.72 * (Math.sin(2 * Math.PI * u + preset.seed * 0.3) ** 2) ** 0.8;
}

function height(preset: WavePreset, t: number, u: number): number {
  const { seed, cycles } = preset;
  const amplitude = preset.height * 0.46 * (1 - 0.78 * t);
  const main = 0.66 * Math.sin(u * cycles * 6.283 + seed + t * 1.5);
  const detail = 0.34 * Math.sin(u * cycles * 11.7 + seed * 2 - t * 2.2);
  return preset.height / 2 + amplitude * envelope(preset, u) * (main + detail);
}

/** One line of the bundle, as cubic curves through regularly spaced points. */
export function linePath(preset: WavePreset, line: number): string {
  const t = rank(preset, line);
  const x = (i: number) => (i / POINTS) * preset.width;
  const y = (i: number) => height(preset, t, i / POINTS);
  const n = (value: number) => String(Math.round(value * 10) / 10);
  let path = `M${n(x(0))} ${n(y(0))}`;
  for (let i = 0; i < POINTS; i++) {
    const leaving = y(i) + (y(i + 1) - y(i - 1)) / 6;
    const arriving = y(i + 1) - (y(i + 2) - y(i)) / 6;
    path += `C${n(x(i + 1 / 3))} ${n(leaving)} ${n(x(i + 2 / 3))} ${n(arriving)} ${n(x(i + 1))} ${n(y(i + 1))}`;
  }
  return path;
}

export function lineOpacity(preset: WavePreset, line: number): number {
  return line === 0 ? 1 : Math.round((0.55 - 0.42 * rank(preset, line)) * 100) / 100;
}
