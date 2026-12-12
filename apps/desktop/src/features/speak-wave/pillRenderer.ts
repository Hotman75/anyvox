// Mini wave of the floating bubble (48 x 22 px, design "ondes-v2" §4): one
// logo packet in the centre whose phase slides right for "I speak" (cyan
// thread) and left for "I listen" (lavender ribbon). Both at once: the
// ribbon behind, the thread in front. At rest, a faint logo silhouette.

import type { LevelEnvelope } from "./envelope";
import { drawRestLine } from "./laneRenderer";
import type { WavePalette, WaveVariant } from "./palette";

const POINTS = 36;
/** Envelope under which a voice is not drawn. */
const QUIET = 0.015;
const PHASE_SPEED: Record<WaveVariant, number> = { speak: 6.2, listen: 4.4 };

export interface PillLayer {
  variant: WaveVariant;
  palette: WavePalette;
  envelope: LevelEnvelope;
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

/** Draws the bubble's wave; `reduced`: no phase slide, damped envelope. */
export function drawPill(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  layers: readonly PillLayer[],
  t: number,
  reduced: boolean,
): void {
  if (layers.length === 0) return;
  const mid = h / 2;
  const maxAmp = h / 2 - 2.5;
  const level = (layer: PillLayer) => Math.min(1, reduced ? layer.envelope.calm : layer.envelope.env);
  // The loudest voice tints the rest line.
  const loudest = layers.reduce((a, b) => (level(b) > level(a) ? b : a));
  drawRestLine(
    ctx,
    w,
    mid,
    loudest.palette,
    Math.max(...layers.map((l) => l.envelope.presence)),
  );
  const quiet = layers.every((l) => level(l) < QUIET);

  ctx.save();
  ctx.lineJoin = "round";
  ctx.lineCap = "round";

  const packet = (layer: PillLayer, env: number, echo: boolean) => {
    const { palette, variant } = layer;
    const filled = variant === "listen";
    const dir = variant === "speak" ? 1 : -1;
    const amp = (quiet ? 0.16 : 0.14 + 0.86 * env) * maxAmp;
    const shift = reduced || quiet ? 0 : t * PHASE_SPEED[variant] * dir;
    const freq = filled ? 1.75 : 2.05;
    const x = (i: number) => 2 + (i / POINTS) * (w - 4);
    const u = (i: number) => -1 + (2 * i) / POINTS;
    const y = (i: number, bell: number, offset: number, scale: number) =>
      mid -
      Math.exp(-u(i) * u(i) * bell) * -Math.sin(Math.PI * freq * u(i) - shift - offset) * amp * scale;

    if (filled && !quiet) {
      ctx.beginPath();
      ctx.moveTo(2, mid);
      for (let i = 0; i <= POINTS; i++) ctx.lineTo(x(i), y(i, 3, 0, 1));
      ctx.lineTo(w - 2, mid);
      ctx.closePath();
      const veil = ctx.createLinearGradient(0, mid - maxAmp, 0, mid + maxAmp);
      veil.addColorStop(0, palette.veilEdge);
      veil.addColorStop(0.5, palette.veilMid);
      veil.addColorStop(1, palette.veilEdge);
      ctx.fillStyle = veil;
      ctx.fill();
    }
    if (echo && !reduced && !quiet) {
      ctx.beginPath();
      for (let i = 0; i <= POINTS; i++) {
        if (i === 0) ctx.moveTo(x(i), y(i, 2.8, 0.95, 0.56));
        else ctx.lineTo(x(i), y(i, 2.8, 0.95, 0.56));
      }
      ctx.strokeStyle = palette.echo;
      ctx.lineWidth = 1;
      ctx.stroke();
    }
    ctx.beginPath();
    for (let i = 0; i <= POINTS; i++) {
      if (i === 0) ctx.moveTo(x(i), y(i, 3, 0, 1));
      else ctx.lineTo(x(i), y(i, 3, 0, 1));
    }
    ctx.strokeStyle = palette.core;
    ctx.lineWidth = quiet ? 1.3 : 1.85;
    ctx.stroke();
  };

  if (quiet) {
    // Rest: the logo's silhouette, small and faint.
    ctx.globalAlpha = 0.3;
    packet(layers[0]!, 0, false);
  } else {
    // Ribbon behind, thread in front.
    const ordered = layers
      .filter((l) => l.variant === "listen")
      .concat(layers.filter((l) => l.variant === "speak"));
    for (const layer of ordered) {
      const env = level(layer);
      if (env <= QUIET) continue;
      ctx.globalAlpha = clamp01((layer.variant === "speak" ? 0.35 : 0.3) + env * 0.9);
      packet(layer, env, layer.variant === "speak");
    }
  }
  ctx.restore();
}
