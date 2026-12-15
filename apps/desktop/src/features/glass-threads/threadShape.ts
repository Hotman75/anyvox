// Shape of one bundle of glass threads: a standing wave held at both ends,
// whose threads fan out from the main one. Pure geometry, in CSS pixels.

const TAU = Math.PI * 2;
/** Width of one turn of the wave, px, and the turns allowed. */
const TURN_PX = 110;
const MIN_TURNS = 1;
const MAX_TURNS = 2.5;
/** How far the threads stand from each other along the wave, radians. */
const SPREAD = 0.16;
/** Slow sway of each thread: size (radians) and speed (radians per second). */
const SWAY = 0.18;
const SWAY_SPEED = 1.1;
/** The last thread bends the other way, this much under the main one. */
const FAN = 1.7;

export interface Bundle {
  width: number;
  height: number;
  /** Number of threads; the first is the main one. */
  threads: number;
  /** Height of the main thread (0..1). */
  level: number;
  /** Shift along the wave, radians: sets two bundles apart. */
  phase: number;
  /** Time of the sway, seconds. */
  time: number;
  /** Space kept above and under the wave, px. */
  margin: number;
}

/** Abscissas of the points of a bundle. */
export function columns(width: number, step: number): number[] {
  const count = Math.max(2, Math.ceil(width / step) + 1);
  return Array.from({ length: count }, (_, i) => (i / (count - 1)) * width);
}

/** Ordinates of every thread at `xs`, main thread first. */
export function threadLines(bundle: Bundle, xs: readonly number[]): number[][] {
  const { width, height, threads, level, phase, time, margin } = bundle;
  const turns = Math.min(MAX_TURNS, Math.max(MIN_TURNS, width / TURN_PX));
  const reach = Math.max(0, height / 2 - margin) * level;
  return Array.from({ length: threads }, (_, i) => {
    const bend = threads > 1 ? 1 - (i / (threads - 1)) * FAN : 1;
    const shift = phase + SPREAD * i + SWAY * Math.sin(SWAY_SPEED * time + i);
    return xs.map((x) => {
      const u = x / width;
      const bell = Math.sin(Math.PI * Math.min(1, Math.max(0, u))) ** 1.5;
      return height / 2 - reach * bend * bell * Math.cos(TAU * turns * (u - 0.5) + shift);
    });
  });
}
