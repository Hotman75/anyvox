// Stand-in for the envelope channel until a direction receives its first
// real batch (an idle direction, or a shell without the channel): turns the
// 30 Hz `Levels` peaks into 20 ms windows numbered on the local clock. Each direction's captured sound is counted as sent (the
// gate is not known here) and no gap is ever reported.

import type { Direction, EnvelopeBatch, Levels } from "./types";

/** Length of one window, ms. */
export const WINDOW_MS = 20;
/** Quietest level kept, dBFS (byte 0). */
const FLOOR_DB = -60;
/**
 * Windows filled at most by one frame: after a pause (no frames), the
 * windows before stay missing rather than copying a stale level.
 */
const MAX_FILL = 3;

/** Byte level (0..255 for -60..0 dBFS) of a linear peak (0..1). */
export function levelByte(peak: number): number {
  // `!(a > b)` also turns NaN into silence.
  if (!(peak > 0)) return 0;
  const db = 20 * Math.log10(Math.min(1, peak));
  if (db <= FLOOR_DB) return 0;
  return Math.round(((db - FLOOR_DB) / -FLOOR_DB) * 255);
}

function batchOf(firstSeq: number, count: number, input: number, output: number): EnvelopeBatch {
  const captured = levelByte(input);
  const played = levelByte(output);
  return {
    firstSeq,
    captured: Array<number>(count).fill(captured),
    sent: Array<number>(count).fill(captured),
    played: Array<number>(count).fill(played),
    gap: Array<boolean>(count).fill(false),
  };
}

export class LevelsWindower {
  private next: number | null = null;

  /** Windows of both directions covered by a frame received at `nowMs`. */
  frame(levels: Levels, nowMs: number): Record<Direction, EnvelopeBatch> {
    const seq = Math.floor(nowMs / WINDOW_MS);
    const first =
      this.next === null || seq < this.next ? seq : Math.max(this.next, seq - MAX_FILL + 1);
    const count = Math.max(1, seq - first + 1);
    this.next = first + count;
    return {
      outbound: batchOf(first, count, levels.outbound.inputPeak, levels.outbound.outputPeak),
      inbound: batchOf(first, count, levels.inbound.inputPeak, levels.inbound.outputPeak),
    };
  }
}
