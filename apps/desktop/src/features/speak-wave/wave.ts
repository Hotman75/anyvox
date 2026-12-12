// "Glass wave" (design "ondes-v2", proposal A), reusable: one canvas, a
// size (a lane of the main window, or the bubble's mini wave) and the
// voices it shows ("I speak", "I listen"). Fed with the 30 Hz peaks, drawn
// outside React; colours come from the theme's CSS variables.

import { LISTEN_TUNING, LevelEnvelope, SPEAK_TUNING } from "./envelope";
import { drawCalmLane, drawLane, logoWavelet } from "./laneRenderer";
import { readPalette, type WavePalette, type WaveVariant } from "./palette";
import { drawPill } from "./pillRenderer";

export type { WaveVariant } from "./palette";

/** `lane`: a lane of the main window; `pill`: the bubble's mini wave. */
export type WaveSize = "lane" | "pill";

export interface GlassWaveOptions {
  size: WaveSize;
  /** Voices drawn: one for a lane; one or both for the bubble. */
  variants: readonly WaveVariant[];
}

/** Device pixel ratio cap: enough for sharp lines, cheap enough at 60 fps. */
const MAX_DPR = 2;

interface Voice {
  variant: WaveVariant;
  envelope: LevelEnvelope;
  palette: WavePalette;
}

export class GlassWave {
  private readonly voices: Voice[];
  private ctx: CanvasRenderingContext2D | null = null;
  private w = 1;
  private h = 1;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly options: GlassWaveOptions,
  ) {
    this.voices = options.variants.map((variant) => ({
      variant,
      envelope: new LevelEnvelope(variant === "speak" ? SPEAK_TUNING : LISTEN_TUNING),
      palette: readPalette(canvas, variant),
    }));
    this.measure();
  }

  /** Reads size and colours again (resize, theme change). */
  measure(): void {
    const dpr = Math.min(MAX_DPR, window.devicePixelRatio || 1);
    const r = this.canvas.getBoundingClientRect();
    this.w = Math.max(1, r.width);
    this.h = Math.max(1, r.height);
    this.canvas.width = Math.round(this.w * dpr);
    this.canvas.height = Math.round(this.h * dpr);
    this.ctx = this.canvas.getContext("2d");
    this.ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
    for (const voice of this.voices) voice.palette = readPalette(this.canvas, voice.variant);
  }

  /** One measured peak (0..1) of `variant`; other voices are ignored. */
  feed(variant: WaveVariant, peak: number): void {
    for (const voice of this.voices) if (voice.variant === variant) voice.envelope.feed(peak);
  }

  /** Moves the smoothing on to `t` (seconds) and draws. */
  frame(t: number, reduced: boolean): void {
    for (const voice of this.voices) voice.envelope.step(t);
    const ctx = this.ctx;
    if (!ctx) return;
    ctx.clearRect(0, 0, this.w, this.h);
    if (this.options.size === "pill") {
      drawPill(ctx, this.w, this.h, this.voices, t, reduced);
      return;
    }
    for (const voice of this.voices) {
      if (reduced) drawCalmLane(ctx, this.w, this.h, voice.variant, voice.palette, voice.envelope);
      else drawLane(ctx, this.w, this.h, voice.variant, voice.palette, voice.envelope, t);
    }
  }
}

/**
 * Bell envelope times a sine: a crest then a trough (the first wave's
 * packet, kept as it was; the glass wave uses `logoWavelet`).
 */
export function packet(u: number, freq: number): number {
  return Math.exp(-u * u * 2.2) * -Math.sin(Math.PI * freq * u);
}

export { logoWavelet };

/**
 * "I speak" lane, kept with its former interface: `feed(peak, t)` then
 * `draw(t)`, under normal motion.
 */
export class SpeakWave {
  private readonly wave: GlassWave;

  constructor(canvas: HTMLCanvasElement) {
    this.wave = new GlassWave(canvas, { size: "lane", variants: ["speak"] });
  }

  measure(): void {
    this.wave.measure();
  }

  feed(peak: number, _t: number): void {
    this.wave.feed("speak", peak);
  }

  draw(t: number): void {
    this.wave.frame(t, false);
  }
}
