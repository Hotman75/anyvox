/**
 * Drawing loop of a wave that slows down when nothing is heard: at the
 * display rate while a level is non-zero, then, after `idleAfterMs` of
 * silence, one frame every `idleIntervalMs` (enough for the faint idle
 * breath), until the next non-zero level.
 */

/** Timers used by the loop; the browser's by default, fakes in tests. */
export interface LoopClock {
  /** Milliseconds, monotonic. */
  now(): number;
  requestFrame(callback: () => void): number;
  cancelFrame(id: number): void;
  setTimer(callback: () => void, ms: number): number;
  clearTimer(id: number): void;
}

export const browserClock: LoopClock = {
  now: () => performance.now(),
  requestFrame: (callback) => requestAnimationFrame(callback),
  cancelFrame: (id) => cancelAnimationFrame(id),
  setTimer: (callback, ms) => window.setTimeout(callback, ms),
  clearTimer: (id) => window.clearTimeout(id),
};

export interface WaveLoopOptions {
  /** Silence after which the loop slows down. */
  idleAfterMs: number;
  /** Time between two frames once slowed down. */
  idleIntervalMs: number;
}

/** A few seconds: the envelope history (about 4 s) has flattened by then. */
export const DEFAULT_LOOP_OPTIONS: WaveLoopOptions = { idleAfterMs: 5_000, idleIntervalMs: 125 };

type Pending = { kind: "none" } | { kind: "frame"; id: number } | { kind: "timer"; id: number };

export class WaveLoop {
  private pending: Pending = { kind: "none" };
  private lastSound: number;
  private running = false;

  constructor(
    private readonly draw: () => void,
    private readonly clock: LoopClock = browserClock,
    private readonly options: WaveLoopOptions = DEFAULT_LOOP_OPTIONS,
  ) {
    this.lastSound = clock.now();
  }

  /** Starts at the display rate (the silence count starts again). */
  start(): void {
    this.cancel();
    this.running = true;
    this.lastSound = this.clock.now();
    this.schedule();
  }

  /** Stops drawing. */
  stop(): void {
    this.running = false;
    this.cancel();
  }

  /** Whether the loop is slowed down. */
  get slowed(): boolean {
    return this.pending.kind === "timer";
  }

  /** A level frame arrived; `sound` if any of its levels is non-zero. */
  levels(sound: boolean): void {
    if (!sound) return;
    this.lastSound = this.clock.now();
    if (this.running && this.slowed) {
      this.cancel();
      this.schedule();
    }
  }

  private tick = (): void => {
    this.pending = { kind: "none" };
    if (!this.running) return;
    this.draw();
    this.schedule();
  };

  private schedule(): void {
    if (this.clock.now() - this.lastSound >= this.options.idleAfterMs) {
      this.pending = {
        kind: "timer",
        id: this.clock.setTimer(this.tick, this.options.idleIntervalMs),
      };
    } else {
      this.pending = { kind: "frame", id: this.clock.requestFrame(this.tick) };
    }
  }

  private cancel(): void {
    if (this.pending.kind === "frame") this.clock.cancelFrame(this.pending.id);
    if (this.pending.kind === "timer") this.clock.clearTimer(this.pending.id);
    this.pending = { kind: "none" };
  }
}
