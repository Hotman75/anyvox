// Smooth scroll position of a trace. Batches arrive about every 50 ms with
// a few windows each; drawn as they come, the trace would jump. The
// position runs on at one window per 20 ms, a little behind the newest
// window, never past it, and is pulled back towards it at every batch.

import { WINDOW_SECONDS } from "./traceHistory";

/** Distance kept behind the newest window, windows (one batch and a bit). */
export const SCROLL_LAG = 3;
/** Beyond this distance from its target the position jumps, windows. */
const MAX_DRIFT = 8;
/** Share of the distance to the target caught up at each batch. */
const CATCH_UP = 0.25;
const WINDOW_MS = WINDOW_SECONDS * 1000;

export class TraceScroll {
  private anchor: number | null = null;
  private anchorAt = 0;
  private newestEnd = 0;

  /** A batch arrived at `nowMs`: `newestEnd` is the newest window + 1. */
  batch(newestEnd: number, nowMs: number): void {
    const target = newestEnd - SCROLL_LAG;
    const current = this.anchor === null ? null : this.position(nowMs);
    this.newestEnd = newestEnd;
    this.anchorAt = nowMs;
    if (current === null || Math.abs(current - target) > MAX_DRIFT) this.anchor = target;
    else this.anchor = current + (target - current) * CATCH_UP;
  }

  /** Forgets the position (the windows were renumbered). */
  reset(): void {
    this.anchor = null;
  }

  /** Position at `nowMs` (window number just after the last one shown). */
  position(nowMs: number): number {
    if (this.anchor === null) return this.newestEnd;
    const run = this.anchor + Math.max(0, nowMs - this.anchorAt) / WINDOW_MS;
    return Math.min(this.newestEnd, run);
  }
}
