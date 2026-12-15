// From envelope bytes to the height of the threads: how loud a sound looks,
// and how fast the threads swell and settle.

/** Quietest level of the envelope bytes, dBFS (byte 0). */
const FLOOR_DB = -60;
/** Linear peak under which the threads stay at rest (background hiss). */
const NOISE = 0.014;
/** Curve lifting quiet speech, and its soft ceiling. */
const GAMMA = 0.58;
const DRIVE = 1.3;
const CEILING = Math.tanh(1.15);
/** Time constants of the rise and of the fall, ms. */
const ATTACK_MS = 32;
const RELEASE_MS = 190;
/** Newest windows of a batch that count: about one batch of sound. */
const RECENT = 3;
/** Under this height a thread is at rest. */
export const AT_REST = 0.01;

/** Height (0..1) of an envelope byte (0..255 for -60..0 dBFS). */
export function heightOf(byte: number): number {
  if (!(byte > 0)) return 0;
  const peak = 10 ** (((Math.min(255, byte) / 255) * -FLOOR_DB + FLOOR_DB) / 20);
  const x = Math.max(0, (peak - NOISE) / (1 - NOISE));
  return Math.min(1, Math.tanh(x ** GAMMA * DRIVE) / CEILING);
}

/** Height of the loudest of the newest windows. */
export function recentHeight(bytes: readonly number[]): number {
  return heightOf(Math.max(0, ...bytes.slice(-RECENT)));
}

/** A height that follows its target: up quickly, down gently. */
export class ThreadLevel {
  value = 0;
  target = 0;

  advance(elapsedMs: number): void {
    const time = this.target > this.value ? ATTACK_MS : RELEASE_MS;
    this.value += (this.target - this.value) * (1 - Math.exp(-Math.max(0, elapsedMs) / time));
    if (this.target === 0 && this.value < AT_REST) this.value = 0;
  }

  /** Straight to the target (no animation). */
  settle(): void {
    this.value = this.target;
  }
}
