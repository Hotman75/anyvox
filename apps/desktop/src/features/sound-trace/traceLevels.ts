// Heights drawn for a run of windows: the crest (loudest window) and the
// RMS (power mean, read over at least `RMS_SPAN` windows so the body of the
// sound shows under its crests). Heights are 0..1 on the dB scale of the
// bytes (0 = -60 dBFS or less, 1 = 0 dBFS), which follows the ear.

import type { TraceHistory, TraceStream } from "./traceHistory";

/** Windows the RMS is read over at least (100 ms). */
export const RMS_SPAN = 5;

/** Linear power of every byte level. */
const POWER = Float64Array.from({ length: 256 }, (_, b) =>
  b === 0 ? 0 : Math.pow(10, ((b / 255) * 60 - 60) / 10),
);

/** Height (0..1) of a byte level. */
export function heightOf(byte: number): number {
  return byte <= 0 ? 0 : byte >= 255 ? 1 : byte / 255;
}

/** Height (0..1) of a mean linear power. */
function heightOfPower(power: number): number {
  if (!(power > 0)) return 0;
  const db = 10 * Math.log10(power);
  return db <= -60 ? 0 : db >= 0 ? 1 : (db + 60) / 60;
}

/** Crest height of `stream` over windows `from .. from + count - 1`. */
export function crestOf(history: TraceHistory, stream: TraceStream, from: number, count: number): number {
  let max = 0;
  for (let seq = from; seq < from + count; seq++) {
    const level = history.level(stream, seq);
    if (level > max) max = level;
  }
  return heightOf(max);
}

/**
 * RMS height of `stream` around windows `from .. from + count - 1`,
 * widened symmetrically to `RMS_SPAN` windows when shorter. Missing
 * windows count as silence.
 */
export function rmsOf(history: TraceHistory, stream: TraceStream, from: number, count: number): number {
  const span = Math.max(count, RMS_SPAN);
  const start = from - Math.floor((span - count) / 2);
  let sum = 0;
  for (let seq = start; seq < start + span; seq++) sum += POWER[history.level(stream, seq)];
  return heightOfPower(sum / span);
}

/** Whether any window of the run is a translation gap. */
export function gapIn(history: TraceHistory, from: number, count: number): boolean {
  for (let seq = from; seq < from + count; seq++) if (history.gap(seq)) return true;
  return false;
}
