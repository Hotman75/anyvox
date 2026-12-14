// Recent sound of one direction, indexed by window number (20 ms each): a
// ring of `capacity` windows. A window received again replaces the former
// one; a window never received reads as empty (silent, no gap).

import type { EnvelopeBatch } from "../../ipc/types";

/** Duration of one window, seconds. */
export const WINDOW_SECONDS = 0.02;

/** Streams kept for every window. */
export type TraceStream = "captured" | "sent" | "played";

/** Number of windows covering `seconds`. */
export function windowsFor(seconds: number): number {
  return Math.max(1, Math.round(seconds / WINDOW_SECONDS));
}

export class TraceHistory {
  private readonly seqs: Float64Array;
  private readonly levels: Record<TraceStream, Uint8Array>;
  private readonly gaps: Uint8Array;
  private newest: number | null = null;

  constructor(readonly capacity: number) {
    this.seqs = new Float64Array(capacity).fill(Number.NaN);
    this.levels = {
      captured: new Uint8Array(capacity),
      sent: new Uint8Array(capacity),
      played: new Uint8Array(capacity),
    };
    this.gaps = new Uint8Array(capacity);
  }

  /** Number of the newest window received; null while empty. */
  get newestSeq(): number | null {
    return this.newest;
  }

  /** Forgets every window. */
  clear(): void {
    this.seqs.fill(Number.NaN);
    this.newest = null;
  }

  /**
   * Stores the windows of `batch`. A batch wholly older than the history
   * means the numbering started again (new engine): the history restarts.
   */
  apply(batch: EnvelopeBatch): void {
    const count = Math.min(
      batch.captured.length,
      batch.sent.length,
      batch.played.length,
      batch.gap.length,
    );
    if (count === 0 || !Number.isFinite(batch.firstSeq)) return;
    const first = Math.floor(batch.firstSeq);
    const last = first + count - 1;
    if (this.newest !== null && last <= this.newest - this.capacity) this.clear();
    for (let i = 0; i < count; i++) {
      const seq = first + i;
      // Older than what the ring keeps once this batch is in.
      if (seq <= Math.max(this.newest ?? last, last) - this.capacity) continue;
      const slot = this.slot(seq);
      this.seqs[slot] = seq;
      this.levels.captured[slot] = byte(batch.captured[i]);
      this.levels.sent[slot] = byte(batch.sent[i]);
      this.levels.played[slot] = byte(batch.played[i]);
      this.gaps[slot] = batch.gap[i] ? 1 : 0;
    }
    if (this.newest === null || last > this.newest) this.newest = last;
  }

  /** Whether window `seq` is held. */
  has(seq: number): boolean {
    return this.seqs[this.slot(seq)] === seq;
  }

  /** Level byte (0..255) of `stream` in window `seq`; 0 if missing. */
  level(stream: TraceStream, seq: number): number {
    const slot = this.slot(seq);
    return this.seqs[slot] === seq ? this.levels[stream][slot] : 0;
  }

  /** Whether the translation ran dry in window `seq`; false if missing. */
  gap(seq: number): boolean {
    const slot = this.slot(seq);
    return this.seqs[slot] === seq && this.gaps[slot] === 1;
  }

  private slot(seq: number): number {
    const m = seq % this.capacity;
    return m < 0 ? m + this.capacity : m;
  }
}

/** A level as a byte; anything broken reads as silence. */
function byte(value: number): number {
  if (!(value > 0)) return 0;
  return value >= 255 ? 255 : Math.round(value);
}
