// One sound trace canvas: the history and scroll of every direction it
// shows, its size and colours, and the drawing. Fed with envelope batches,
// drawn outside React.

import type { Direction, EnvelopeBatch } from "../../ipc/types";
import { TraceHistory, windowsFor } from "./traceHistory";
import { readTracePalette } from "./tracePalette";
import { drawTraces, type TraceLayer } from "./traceRenderer";
import { TraceScroll } from "./traceScroll";

/** Device pixel ratio cap: enough for sharp bars, cheap enough at 60 fps. */
const MAX_DPR = 2;

interface Track extends TraceLayer {
  direction: Direction;
  scroll: TraceScroll;
}

export class SoundTraceCanvas {
  private readonly tracks: Track[];
  private readonly span: number;
  private ctx: CanvasRenderingContext2D | null = null;
  private w = 1;
  private h = 1;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    directions: readonly Direction[],
    seconds: number,
  ) {
    this.span = windowsFor(seconds);
    // Drawn in order: the inbound direction behind, the outbound in front.
    const ordered = [...directions].sort((a, b) => (a === b ? 0 : a === "inbound" ? -1 : 1));
    this.tracks = ordered.map((direction) => ({
      direction,
      history: new TraceHistory(this.span),
      scroll: new TraceScroll(),
      palette: readTracePalette(canvas, direction),
      end: 0,
    }));
    this.measure();
  }

  /** Whether a direction is shown here. */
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
    for (const track of this.tracks) {
      track.palette = readTracePalette(this.canvas, track.direction);
    }
  }

  /** Stores a batch of `direction`; `restart`: its windows were renumbered. */
  feed(direction: Direction, batch: EnvelopeBatch, restart: boolean, nowMs: number): void {
    for (const track of this.tracks) {
      if (track.direction !== direction) continue;
      if (restart) {
        track.history.clear();
        track.scroll.reset();
      }
      track.history.apply(batch);
      const newest = track.history.newestSeq;
      if (newest !== null) track.scroll.batch(newest + 1, nowMs);
    }
  }

  /**
   * Draws at `nowMs`. `smooth`: the scroll runs between batches; otherwise
   * (reduced motion) the newest window stands at the right edge.
   */
  draw(nowMs: number, smooth: boolean): void {
    const ctx = this.ctx;
    if (!ctx) return;
    for (const track of this.tracks) {
      const newest = track.history.newestSeq;
      track.end = smooth ? track.scroll.position(nowMs) : newest === null ? 0 : newest + 1;
    }
    ctx.clearRect(0, 0, this.w, this.h);
    drawTraces(ctx, this.w, this.h, this.tracks, this.span);
  }
}
