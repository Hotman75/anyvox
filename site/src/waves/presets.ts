/** Settings of one bundle of lines. */
export interface WavePreset {
  width: number;
  height: number;
  lines: number;
  seed: number;
  /** Number of main oscillations over the width. */
  cycles: number;
  /** Thickness of the leading line, in pixels. */
  lead: number;
  from: string;
  to: string;
  /** True: edge to edge. False: the ends narrow and fade out. */
  bleed: boolean;
}

const LILAC = "#b9a4ff";
const SKY = "#60cdff";

const mode = { width: 400, height: 92, lines: 9, cycles: 3.2, lead: 3, bleed: false };
const bleed = { width: 1440, bleed: true };

export const WAVES = {
  hero: { ...bleed, height: 430, lines: 26, seed: 2.2, cycles: 2.4, lead: 4, from: LILAC, to: SKY },
  scene: { ...bleed, height: 760, lines: 14, seed: 5, cycles: 1.6, lead: 1.2, from: "#6b5cff", to: "#2f7bff" },
  call: { ...mode, seed: 1, from: LILAC, to: SKY },
  listen: { ...mode, seed: 3, from: LILAC, to: "#d2c4ff" },
  speak: { ...mode, seed: 5, from: SKY, to: "#9ad4ff" },
  end: { ...bleed, height: 340, lines: 18, seed: 7, cycles: 2, lead: 1.5, from: LILAC, to: SKY },
} satisfies Record<string, WavePreset>;

export type WaveName = keyof typeof WAVES;
