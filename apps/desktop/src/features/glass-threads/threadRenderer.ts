// Draws bundles of glass threads: a translucent blade between the outer
// threads, then the threads, the main one sharp with a soft halo.

import type { Glass, ThreadPalette } from "./threadPalette";
import { AT_REST } from "./threadLevel";
import { columns, threadLines } from "./threadShape";

/** One direction to draw. */
export interface ThreadLayer {
  palette: ThreadPalette;
  /** Heights (0..1) of the sound heard and of the translation played. */
  original: number;
  translation: number;
  /** Shift along the wave, radians. */
  phase: number;
}

interface Look {
  step: number;
  margin: number;
  originalThreads: number;
  translationThreads: number;
  mainWidth: number;
  thinWidth: number;
}

/** In a lane: full bundles. In the bubble: few threads, thicker. */
const WIDE: Look = {
  step: 2,
  margin: 3,
  originalThreads: 4,
  translationThreads: 4,
  mainWidth: 1.8,
  thinWidth: 0.8,
};
const SMALL: Look = {
  step: 1,
  margin: 2,
  originalThreads: 1,
  translationThreads: 2,
  mainWidth: 1.8,
  thinWidth: 1,
};
/** Canvas width under which the small look is used, px. */
const SMALL_PX = 80;

/** The original stands behind: fainter, and shifted along the wave. */
const ORIGINAL_FORCE = 0.65;
const ORIGINAL_PHASE = 1.5;
/** Part of the width over which everything fades at each end. */
const END_FADE = 0.1;

/** Glass of the blade: slices of its thickness laid over each other, denser at the edges. */
const BLADE: readonly (readonly [from: number, to: number, alpha: number])[] = [
  [0, 1, 0.14],
  [0, 0.5, 0.06],
  [0, 0.25, 0.12],
  [0, 0.1, 0.16],
  [0.7, 1, 0.1],
  [0.88, 1, 0.14],
];
const BLADE_FORCE = 0.5;
/** White reflection inside the blade, near its top. */
const GLINT = { from: 0.14, to: 0.26, alpha: 0.22 };

function path(ctx: CanvasRenderingContext2D, xs: readonly number[], ys: readonly number[]): void {
  ctx.beginPath();
  for (let i = 0; i < xs.length; i++) ctx.lineTo(xs[i], ys[i]);
}

/** Fills the slice `from`..`to` (0..1) of the thickness between two edges. */
function slice(
  ctx: CanvasRenderingContext2D,
  xs: readonly number[],
  top: readonly number[],
  bottom: readonly number[],
  from: number,
  to: number,
): void {
  const at = (i: number, k: number) => top[i] + (bottom[i] - top[i]) * k;
  ctx.beginPath();
  for (let i = 0; i < xs.length; i++) ctx.lineTo(xs[i], at(i, from));
  for (let i = xs.length - 1; i >= 0; i--) ctx.lineTo(xs[i], at(i, to));
  ctx.closePath();
  ctx.fill();
}

function blade(
  ctx: CanvasRenderingContext2D,
  xs: readonly number[],
  first: readonly number[],
  last: readonly number[],
  glass: Glass,
  force: number,
): void {
  const top = first.map((y, i) => Math.min(y, last[i]));
  const bottom = first.map((y, i) => Math.max(y, last[i]));
  ctx.fillStyle = glass.core;
  for (const [from, to, alpha] of BLADE) {
    ctx.globalAlpha = alpha * force;
    slice(ctx, xs, top, bottom, from, to);
  }
  ctx.fillStyle = "#ffffff";
  ctx.globalAlpha = GLINT.alpha * force;
  slice(ctx, xs, top, bottom, GLINT.from, GLINT.to);
}

/** Colour along a thread: bright in the middle, darker at the ends. */
function along(ctx: CanvasRenderingContext2D, width: number, glass: Glass): CanvasGradient {
  const g = ctx.createLinearGradient(0, 0, width, 0);
  g.addColorStop(0, glass.tail);
  g.addColorStop(0.25, glass.core);
  g.addColorStop(0.5, glass.bright);
  g.addColorStop(0.75, glass.core);
  g.addColorStop(1, glass.tail);
  return g;
}

function thread(
  ctx: CanvasRenderingContext2D,
  xs: readonly number[],
  ys: readonly number[],
  glass: Glass,
  line: CanvasGradient,
  width: number,
  force: number,
): void {
  path(ctx, xs, ys);
  ctx.strokeStyle = glass.core;
  ctx.globalAlpha = 0.08 * force;
  ctx.lineWidth = width * 5;
  ctx.stroke();
  ctx.globalAlpha = 0.12 * force;
  ctx.lineWidth = width * 2.6;
  ctx.stroke();
  ctx.strokeStyle = line;
  ctx.globalAlpha = force;
  ctx.lineWidth = width;
  ctx.stroke();
}

/** Clears the canvas (`w` × `h` CSS px) and draws `layers`, first behind. */
export function drawThreads(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  layers: readonly ThreadLayer[],
  time: number,
): void {
  const look = w < SMALL_PX ? SMALL : WIDE;
  const xs = columns(w, look.step);
  ctx.clearRect(0, 0, w, h);
  ctx.lineJoin = "round";

  if (layers.length > 0) {
    ctx.globalAlpha = 1;
    ctx.strokeStyle = layers[0].palette.rest;
    ctx.lineWidth = 1;
    path(ctx, [0, w], [h / 2, h / 2]);
    ctx.stroke();
  }

  const bundle = (glass: Glass, level: number, threads: number, phase: number, force: number) => {
    if (level < AT_REST) return;
    const lines = threadLines(
      { width: w, height: h, threads, level, phase, time, margin: look.margin },
      xs,
    );
    if (threads > 1) blade(ctx, xs, lines[0], lines[threads - 1], glass, BLADE_FORCE * force);
    const line = along(ctx, w, glass);
    for (let i = threads - 1; i > 0; i--) {
      thread(ctx, xs, lines[i], glass, line, look.thinWidth, force * (0.75 - 0.12 * i));
    }
    thread(ctx, xs, lines[0], glass, line, look.mainWidth, force);
  };
  // Every original behind every translation.
  for (const { palette, original, phase } of layers) {
    bundle(
      palette.original,
      original,
      look.originalThreads,
      phase + ORIGINAL_PHASE,
      ORIGINAL_FORCE,
    );
  }
  for (const { palette, translation, phase } of layers) {
    bundle(palette.translation, translation, look.translationThreads, phase, 1);
  }

  // Both ends fade out, halo and rest line included.
  const mask = ctx.createLinearGradient(0, 0, w, 0);
  mask.addColorStop(0, "rgba(0, 0, 0, 0)");
  mask.addColorStop(END_FADE, "#000");
  mask.addColorStop(1 - END_FADE, "#000");
  mask.addColorStop(1, "rgba(0, 0, 0, 0)");
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "destination-in";
  ctx.fillStyle = mask;
  ctx.fillRect(0, 0, w, h);
  ctx.globalCompositeOperation = "source-over";
}
