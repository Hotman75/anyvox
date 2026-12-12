// Turns the 30 Hz peak frames (0..1) into a smooth envelope, with no hard
// threshold: a noise floor, a perceptual gamma curve and a soft limiter,
// then attack/release smoothing that does not depend on the frame rate.
// A short time history lets the drawing read the envelope back in the past
// (`sampleAt`), so a syllable travels across the lane without drifting.
// Values from internal design "ondes-v2", proposal A ("glass wave").

/** Conditioning and smoothing of one wave. Times in seconds. */
export interface EnvelopeTuning {
  /** Peak under which the input counts as silence. */
  noiseFloor: number;
  /** Perceptual curve: under 1, soft voices show more. */
  gamma: number;
  /** Gain before the soft limiter. */
  gain: number;
  tauAttack: number;
  tauRelease: number;
}

export const SPEAK_TUNING: EnvelopeTuning = {
  noiseFloor: 0.014,
  gamma: 0.56,
  gain: 1.15,
  tauAttack: 0.032,
  tauRelease: 0.175,
};

export const LISTEN_TUNING: EnvelopeTuning = {
  noiseFloor: 0.014,
  gamma: 0.58,
  gain: 1.12,
  tauAttack: 0.055,
  tauRelease: 0.245,
};

/** Presence rises fast when a voice starts and fades slowly after it. */
const TAU_PRESENCE_IN = 0.085;
const TAU_PRESENCE_OUT = 0.62;
/** Heavily damped envelope for reduced motion. */
const TAU_CALM = 0.28;
/** Envelope from which the wave counts as active. */
const ACTIVE_ENVELOPE = 0.02;
/** History: 320 points about every 12 ms, about 4 s. */
const HISTORY = 320;
const PUSH_INTERVAL = 0.012;
/** Longest step taken at once (after a stall, the tab hidden…). */
const MAX_STEP = 0.1;
const LIMITER = Math.tanh(1.15);

/** Useful energy (0..~1.06) of one measured `peak`; 0 at or under the floor. */
export function conditionPeak(peak: number, tuning: EnvelopeTuning): number {
  // `!(a > b)` also turns NaN into silence.
  if (!(peak > tuning.noiseFloor)) return 0;
  const norm = Math.min(1, (peak - tuning.noiseFloor) / (1 - tuning.noiseFloor));
  return Math.tanh(Math.pow(norm, tuning.gamma) * tuning.gain * 1.15) / LIMITER;
}

/** Smoothing factor for a step of `dt` with time constant `tau`. */
function follow(dt: number, tau: number): number {
  return 1 - Math.exp(-dt / tau);
}

export class LevelEnvelope {
  /** Smoothed envelope (attack/release). */
  env = 0;
  /** Damped envelope, for reduced motion. */
  calm = 0;
  /** 0 at rest, 1 while a voice is there. */
  presence = 0;

  private target = 0;
  private last: number | null = null;
  private readonly times = new Float64Array(HISTORY);
  private readonly values = new Float32Array(HISTORY);
  private head = -1;
  private count = 0;
  private lastPush = -Infinity;

  constructor(private readonly tuning: EnvelopeTuning) {}

  /** A new measured peak (0..1); it becomes the target of the smoothing. */
  feed(peak: number): void {
    this.target = conditionPeak(Math.min(1, Math.max(0, peak)), this.tuning);
  }

  /** Moves the smoothing on to time `t` (seconds, never going back). */
  step(t: number): void {
    const dt = this.last === null ? 0 : Math.min(MAX_STEP, Math.max(0, t - this.last));
    this.last = t;
    if (dt > 0) {
      const tau = this.target > this.env ? this.tuning.tauAttack : this.tuning.tauRelease;
      this.env += (this.target - this.env) * follow(dt, tau);
      if (this.env < 0.0005 && this.target === 0) this.env = 0;
      this.calm += (this.target - this.calm) * follow(dt, TAU_CALM);
      const active = this.env > ACTIVE_ENVELOPE ? 1 : 0;
      const tauP = active > this.presence ? TAU_PRESENCE_IN : TAU_PRESENCE_OUT;
      this.presence += (active - this.presence) * follow(dt, tauP);
    }
    if (t - this.lastPush >= PUSH_INTERVAL) {
      this.head = (this.head + 1) % HISTORY;
      this.times[this.head] = t;
      this.values[this.head] = this.env;
      if (this.count < HISTORY) this.count += 1;
      this.lastPush = t;
    }
  }

  /** Slot of the `i`-th oldest point of the history. */
  private slot(i: number): number {
    return (this.head - this.count + 1 + i + HISTORY) % HISTORY;
  }

  /**
   * Envelope as it was at time `t`, interpolated in the history; the
   * current one after the last point, 0 before the first.
   */
  sampleAt(t: number): number {
    if (this.count === 0) return this.env;
    const newest = this.slot(this.count - 1);
    if (t >= this.times[newest]) return this.values[newest];
    if (t < this.times[this.slot(0)]) return 0;
    // Last point at or before `t` (the history is in time order).
    let lo = 0;
    let hi = this.count - 1;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (this.times[this.slot(mid)] <= t) lo = mid;
      else hi = mid;
    }
    const a = this.slot(lo);
    const b = this.slot(hi);
    const span = this.times[b] - this.times[a];
    const f = span > 1e-6 ? (t - this.times[a]) / span : 0;
    return this.values[a] + (this.values[b] - this.values[a]) * f;
  }
}
