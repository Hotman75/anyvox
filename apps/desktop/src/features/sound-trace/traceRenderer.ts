// Draws the sound traces of one or more directions on a canvas, scrolling
// right to left (newest window at the right edge). Two bands, each mirrored
// around its own rest line:
// - top: the original sent to the translation service; the sound captured
//   but not sent shows as a faint neutral ghost beyond it;
// - bottom: the translation played; where it ran dry the column is tinted
//   with the warning colour and its rest line turns into a warning mark.
// Every band shows the crest (loudest window, light) behind the RMS body
// (solid). Several directions (the bubble) overlay in the same bands.
// Canvas 2D, rectangles only, no shadow.

import type { TraceHistory } from "./traceHistory";
import { crestOf, gapIn, rmsOf } from "./traceLevels";
import type { TracePalette } from "./tracePalette";

export interface TraceLayer {
  history: TraceHistory;
  palette: TracePalette;
  /**
   * Scroll position: number of the window just after the newest one shown
   * (fractional while scrolling smoothly).
   */
  end: number;
}

/** Space between the two bands, px. */
const BAND_GAP = 2;
/** Thickness of the gap mark, px. */
const GAP_MARK = 2;

interface Band {
  mid: number;
  /** Half height available for the sound, px. */
  half: number;
}

/** Geometry of the two bands in a canvas `h` px high. */
export function bandsOf(h: number): { original: Band; played: Band } {
  const band = Math.max(2, (h - BAND_GAP) / 2);
  return {
    original: { mid: band / 2, half: Math.max(1, band / 2 - 0.5) },
    played: { mid: h - band / 2, half: Math.max(1, band / 2 - 0.5) },
  };
}

/** Run of windows drawn as one column. */
interface Column {
  from: number;
  count: number;
  x: number;
  width: number;
}

/**
 * Calls `each` for every column of `span` windows ending at `end`, `w` px
 * wide: one window per column, or several when windows are under a pixel
 * (runs aligned on their numbers, so they do not shimmer while scrolling).
 */
export function forEachColumn(
  w: number,
  span: number,
  end: number,
  column: Column,
  each: (column: Column) => void,
): void {
  const px = w / span;
  const run = Math.max(1, Math.ceil(1 / px));
  const start = Math.floor((end - span) / run) * run;
  for (let from = start; from < end; from += run) {
    const x0 = Math.max(0, w - (end - from) * px);
    const x1 = Math.min(w, w - (end - from - run) * px);
    if (x1 <= x0) continue;
    column.from = from;
    column.count = run;
    column.x = x0;
    column.width = x1 - x0;
    each(column);
  }
}

/** Reused by every draw: drawing is synchronous. */
const COLUMN: Column = { from: 0, count: 1, x: 0, width: 0 };

function mirrored(ctx: CanvasRenderingContext2D, c: Column, band: Band, height: number): void {
  if (height <= 0) return;
  const a = height * band.half;
  ctx.fillRect(c.x, band.mid - a, c.width, a * 2);
}

/** The part of a mirrored bar between heights `inner` and `outer`. */
function ring(ctx: CanvasRenderingContext2D, c: Column, band: Band, inner: number, outer: number): void {
  if (outer <= inner) return;
  const a = inner * band.half;
  const b = outer * band.half;
  ctx.fillRect(c.x, band.mid - b, c.width, b - a);
  ctx.fillRect(c.x, band.mid + a, c.width, b - a);
}

function restLine(ctx: CanvasRenderingContext2D, w: number, band: Band): void {
  ctx.fillRect(0, band.mid - 0.5, w, 1);
}

/** Draws `layers` (the last one on top) showing `span` windows. */
export function drawTraces(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  layers: readonly TraceLayer[],
  span: number,
): void {
  if (layers.length === 0) return;
  const { original, played } = bandsOf(h);
  ctx.save();
  ctx.fillStyle = layers[0]!.palette.ghost;
  restLine(ctx, w, original);
  restLine(ctx, w, played);

  for (const { history, palette, end } of layers) {
    const pass = (style: string, each: (c: Column) => void) => {
      ctx.fillStyle = style;
      forEachColumn(w, span, end, COLUMN, each);
    };
    // Captured but not sent: the ghost beyond the original's crest.
    pass(palette.ghost, (c) =>
      ring(
        ctx,
        c,
        original,
        crestOf(history, "sent", c.from, c.count),
        crestOf(history, "captured", c.from, c.count),
      ),
    );
    pass(palette.originalCrest, (c) =>
      mirrored(ctx, c, original, crestOf(history, "sent", c.from, c.count)),
    );
    pass(palette.originalBody, (c) =>
      mirrored(ctx, c, original, rmsOf(history, "sent", c.from, c.count)),
    );
    pass(palette.gapSoft, (c) => {
      if (gapIn(history, c.from, c.count)) {
        ctx.fillRect(c.x, played.mid - played.half, c.width, played.half * 2);
      }
    });
    pass(palette.playedCrest, (c) =>
      mirrored(ctx, c, played, crestOf(history, "played", c.from, c.count)),
    );
    pass(palette.playedBody, (c) =>
      mirrored(ctx, c, played, rmsOf(history, "played", c.from, c.count)),
    );
    pass(palette.gapMark, (c) => {
      if (gapIn(history, c.from, c.count)) {
        ctx.fillRect(c.x, played.mid - GAP_MARK / 2, c.width, GAP_MARK);
      }
    });
  }
  ctx.restore();
}
