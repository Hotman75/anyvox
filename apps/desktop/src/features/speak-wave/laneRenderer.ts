// "Glass wave" in a lane of the main window (design "ondes-v2", proposal A):
// a continuous envelope carried by a phase-locked carrier, so each syllable
// draws the logo's crest-then-trough. "I speak" travels left to right as a
// sharp cyan thread with a ghost harmonic; "I listen" travels right to left
// as a translucent lavender ribbon. Canvas 2D without `shadowBlur` (the
// glow is a wide, faint stroke) and no allocation per frame.

import type { LevelEnvelope } from "./envelope";
import type { WavePalette, WaveVariant } from "./palette";

interface LaneShape {
  /** +1: left to right; -1: right to left. */
  dir: 1 | -1;
  /** Advection speed, px/s. */
  speed: number;
  /** Carrier wavelength, px. */
  lambda: number;
  /** Carrier phase speed, relative to the advection speed. */
  phaseRatio: number;
  /** Speed of the rest breathing, rad/s. */
  idleSpeed: number;
  halo: number;
  /** Span of the still logo under reduced motion, px. */
  calmSpan: number;
  calmFreq: number;
}

const SHAPES: Record<WaveVariant, LaneShape> = {
  speak: {
    dir: 1,
    speed: 148,
    lambda: 58,
    phaseRatio: 1.16,
    idleSpeed: 1.7,
    halo: 6.5,
    calmSpan: 116,
    calmFreq: 2.0,
  },
  listen: {
    dir: -1,
    speed: 106,
    lambda: 84,
    phaseRatio: 1.1,
    idleSpeed: 1.15,
    halo: 5.5,
    calmSpan: 138,
    calmFreq: 1.55,
  },
};

/**
 * Rest breathing, px: a barely visible motion telling the channel is open.
 * Still to be confirmed by the owner (0 makes the line perfectly still).
 */
const IDLE_BREATH_PX = 0.65;
const MAX_POINTS = 110;

/** Point buffers reused by every lane: drawing is synchronous. */
const MAIN = new Float32Array((MAX_POINTS + 1) * 2);
const SECOND = new Float32Array((MAX_POINTS + 1) * 2);

function clamp(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v;
}

function smoothstep(a: number, b: number, x: number): number {
  const k = clamp((x - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
}

/** The logo's wavelet: small trough, big crest, big trough, small crest. */
export function logoWavelet(u: number, freq: number): number {
  return Math.exp(-u * u * 2.35) * -Math.sin(Math.PI * freq * u);
}

/** Thin glass line, faded at both ends, tinted in the centre when active. */
export function drawRestLine(
  ctx: CanvasRenderingContext2D,
  w: number,
  mid: number,
  palette: WavePalette,
  presence: number,
): void {
  const g = ctx.createLinearGradient(0, 0, w, 0);
  g.addColorStop(0, "rgba(0, 0, 0, 0)");
  g.addColorStop(0.12, palette.rest);
  g.addColorStop(0.5, presence > 0.05 ? palette.restMid : palette.rest);
  g.addColorStop(0.88, palette.rest);
  g.addColorStop(1, "rgba(0, 0, 0, 0)");
  ctx.strokeStyle = g;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, mid);
  ctx.lineTo(w, mid);
  ctx.stroke();
}

function tracePath(ctx: CanvasRenderingContext2D, points: Float32Array, n: number): void {
  ctx.beginPath();
  ctx.moveTo(points[0], points[1]);
  for (let i = 1; i <= n; i++) ctx.lineTo(points[i * 2], points[i * 2 + 1]);
}

/** Travelling wave of one lane at time `t` (seconds). */
export function drawLane(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  variant: WaveVariant,
  palette: WavePalette,
  envelope: LevelEnvelope,
  t: number,
): void {
  const shape = SHAPES[variant];
  const speak = variant === "speak";
  const mid = h / 2;
  const maxAmp = Math.max(8, h / 2 - 4.5);
  drawRestLine(ctx, w, mid, palette, envelope.presence);

  const k1 = (Math.PI * 2) / shape.lambda;
  const omega = k1 * shape.speed * shape.phaseRatio;
  const edgeFade = Math.min(20, w * 0.14);
  const n = clamp(Math.round(w / 2.2), 48, MAX_POINTS);
  let maxVal = 0;

  for (let i = 0; i <= n; i++) {
    const x = (i / n) * w;
    // Distance from the edge the voice enters by.
    const d = speak ? x : w - x;
    const win = smoothstep(0, edgeFade, x) * smoothstep(w, w - edgeFade, x);
    const env = envelope.sampleAt(t - d / shape.speed);
    const phase = k1 * d - omega * t;
    const carrier = -Math.sin(phase) * 0.84 - Math.sin(phase * 1.92 + 0.55) * 0.16;
    const idle = Math.sin(d * 0.055 - t * shape.idleSpeed) * IDLE_BREATH_PX;
    const dy = clamp((env * maxAmp * carrier + idle * (1 - env * 0.85)) * win, -maxAmp, maxAmp);
    MAIN[i * 2] = x;
    MAIN[i * 2 + 1] = mid - dy;
    if (Math.abs(dy) > maxVal) maxVal = Math.abs(dy);
    SECOND[i * 2] = x;
    if (speak) {
      // Ghost harmonic, out of phase: the "prism" of the glass.
      const dy2 = env * maxAmp * 0.56 * -Math.sin(phase * 1.12 - 0.92) * win;
      SECOND[i * 2 + 1] = mid - clamp(dy2, -maxAmp, maxAmp);
    } else {
      // Counter-envelope: the lower edge of the ribbon.
      const back = -dy * 0.44 + env * maxAmp * 0.24 * -Math.sin(phase - 0.68) * win;
      SECOND[i * 2 + 1] = mid - clamp(back, -maxAmp * 0.72, maxAmp * 0.72);
    }
  }
  if (maxVal < 0.25) return;

  const presence = envelope.presence;
  ctx.save();
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  // Horizontal gradient oriented in the direction of travel.
  const from = shape.dir > 0 ? 0 : w;
  const grad = ctx.createLinearGradient(from, 0, w - from, 0);
  grad.addColorStop(0, palette.tail);
  grad.addColorStop(0.24, palette.bright);
  grad.addColorStop(0.62, palette.core);
  grad.addColorStop(1, palette.tail);

  if (speak) {
    if (presence > 0.02) {
      tracePath(ctx, SECOND, n);
      ctx.strokeStyle = palette.echo;
      ctx.lineWidth = 1.15;
      ctx.globalAlpha = 0.22 + 0.78 * presence;
      ctx.stroke();
    }
    tracePath(ctx, MAIN, n);
    ctx.strokeStyle = palette.halo;
    ctx.lineWidth = shape.halo;
    ctx.globalAlpha = 0.25 + 0.75 * presence;
    ctx.stroke();
    ctx.strokeStyle = grad;
    ctx.lineWidth = 2 + envelope.env * 0.35;
    ctx.globalAlpha = 0.36 + 0.64 * presence;
    ctx.stroke();
  } else {
    // Veil between the wave and its counter-envelope.
    ctx.beginPath();
    ctx.moveTo(MAIN[0], MAIN[1]);
    for (let i = 1; i <= n; i++) ctx.lineTo(MAIN[i * 2], MAIN[i * 2 + 1]);
    for (let i = n; i >= 0; i--) ctx.lineTo(SECOND[i * 2], SECOND[i * 2 + 1]);
    ctx.closePath();
    const veil = ctx.createLinearGradient(0, mid - maxAmp, 0, mid + maxAmp);
    veil.addColorStop(0, palette.veilEdge);
    veil.addColorStop(0.5, palette.veilMid);
    veil.addColorStop(1, palette.veilEdge);
    ctx.fillStyle = veil;
    ctx.globalAlpha = 0.3 + 0.7 * presence;
    ctx.fill();

    tracePath(ctx, SECOND, n);
    ctx.strokeStyle = palette.echo;
    ctx.lineWidth = 1.05;
    ctx.globalAlpha = 0.2 + 0.65 * presence;
    ctx.stroke();

    tracePath(ctx, MAIN, n);
    ctx.strokeStyle = palette.halo;
    ctx.lineWidth = shape.halo;
    ctx.globalAlpha = 0.25 + 0.7 * presence;
    ctx.stroke();
    ctx.strokeStyle = grad;
    ctx.lineWidth = 1.9;
    ctx.globalAlpha = 0.38 + 0.62 * presence;
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * Reduced motion: the logo's still silhouette in the centre, no travel nor
 * phase drift; only its height and opacity follow the damped envelope.
 */
export function drawCalmLane(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  variant: WaveVariant,
  palette: WavePalette,
  envelope: LevelEnvelope,
): void {
  const shape = SHAPES[variant];
  const mid = h / 2;
  const env = Math.min(1, envelope.calm);
  const presence = clamp(env * 2.4, 0, 1);
  drawRestLine(ctx, w, mid, palette, presence);

  // At most 62 % of the useful height.
  const maxAmp = (h / 2 - 4) * 0.62;
  const amp = (0.1 + 0.9 * env) * maxAmp;
  const span = Math.min(w * 0.72, shape.calmSpan);
  const cx = w / 2;
  const steps = 64;
  const x = (u: number) => cx + u * (span / 2);
  const y = (u: number) => mid - logoWavelet(u, shape.calmFreq) * amp;

  ctx.save();
  ctx.globalAlpha = 0.24 + 0.76 * presence;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  if (variant === "listen") {
    ctx.beginPath();
    ctx.moveTo(x(-1), mid);
    for (let i = 0; i <= steps; i++) {
      const u = -1 + (2 * i) / steps;
      ctx.lineTo(x(u), y(u));
    }
    ctx.lineTo(x(1), mid);
    ctx.closePath();
    const veil = ctx.createLinearGradient(0, mid - maxAmp, 0, mid + maxAmp);
    veil.addColorStop(0, palette.veilEdge);
    veil.addColorStop(0.5, palette.veilMid);
    veil.addColorStop(1, palette.veilEdge);
    ctx.fillStyle = veil;
    ctx.fill();
  }
  ctx.beginPath();
  for (let i = 0; i <= steps; i++) {
    const u = -1 + (2 * i) / steps;
    if (i === 0) ctx.moveTo(x(u), y(u));
    else ctx.lineTo(x(u), y(u));
  }
  ctx.strokeStyle = palette.core;
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.restore();
}
