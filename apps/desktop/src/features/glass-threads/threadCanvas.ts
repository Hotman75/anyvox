// One canvas of glass threads: the levels of every direction it shows, its
// size and colours. Fed with envelope batches, drawn outside React.

import type { Direction, EnvelopeBatch } from "../../ipc/types";
import { recentHeight, ThreadLevel } from "./threadLevel";
import { readThreadPalette, type ThreadPalette } from "./threadPalette";
import { drawThreads } from "./threadRenderer";

/** Device pixel ratio cap: enough for sharp lines, cheap enough at 60 fps. */
const MAX_DPR = 2;
/** Longest step of the levels, ms (after a pause of the animation). */
const MAX_STEP_MS = 100;

interface Track {
  direction: Direction;
  palette: ThreadPalette;
  original: ThreadLevel;
  translation: ThreadLevel;
  phase: number;
}

export class ThreadCanvas {
  private readonly tracks: Track[];
  private ctx: CanvasRenderingContext2D | null = null;
  private w = 1;
  private h = 1;
  private last: number | null = null;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    directions: readonly Direction[],
  ) {
    this.tracks = directions.map((direction, i) => ({
      direction,
      palette: readThreadPalette(canvas, direction),
      original: new ThreadLevel(),
      translation: new ThreadLevel(),
      // Two directions in one canvas mirror each other, so both stay visible.
      phase: i * Math.PI,
    }));
    this.measure();
  }

  shows(direction: Direction): boolean {
    return this.tracks.some((t) => t.direction === direction);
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
    for (const t of this.tracks) t.palette = readThreadPalette(this.canvas, t.direction);
  }

  /** New sound of `direction`. */
  feed(direction: Direction, batch: EnvelopeBatch): void {
    for (const t of this.tracks) {
      if (t.direction !== direction) continue;
      t.original.target = recentHeight(batch.captured);
      t.translation.target = recentHeight(batch.played);
    }
  }

  /** No more sound comes: every thread goes back to rest. */
  silence(): void {
    for (const t of this.tracks) t.original.target = t.translation.target = 0;
  }

  /** Whether every thread is at rest, with no sound to rise to. */
  get resting(): boolean {
    return this.tracks.every((t) =>
      [t.original, t.translation].every((l) => l.value === 0 && l.target === 0),
    );
  }

  /** Draws at `nowMs`; without `animate`, heights are set at once and nothing sways. */
  draw(nowMs: number, animate: boolean): void {
    const elapsed = this.last === null ? 0 : Math.min(MAX_STEP_MS, nowMs - this.last);
    this.last = nowMs;
    for (const t of this.tracks) {
      for (const level of [t.original, t.translation]) {
        if (animate) level.advance(elapsed);
        else level.settle();
      }
    }
    // The animation pauses at rest: the next sound starts from a fresh clock.
    if (this.resting) this.last = null;
    if (!this.ctx) return;
    const layers = this.tracks.map((t) => ({
      palette: t.palette,
      original: t.original.value,
      translation: t.translation.value,
      phase: t.phase,
    }));
    drawThreads(this.ctx, this.w, this.h, layers, animate ? nowMs / 1000 : 0);
  }
}
