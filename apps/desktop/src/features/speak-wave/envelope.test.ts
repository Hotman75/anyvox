import { describe, expect, it } from "vitest";
import { conditionPeak, LevelEnvelope, LISTEN_TUNING, SPEAK_TUNING } from "./envelope";

/** Feeds `peak` every 1/30 s for `seconds`, from `t0`; returns the end time. */
function run(envelope: LevelEnvelope, peak: number, t0: number, seconds: number): number {
  let t = t0;
  for (let i = 0; i < seconds * 30; i++) {
    envelope.feed(peak);
    t += 1 / 30;
    envelope.step(t);
  }
  return t;
}

describe("conditionPeak", () => {
  it("has no hard threshold above the noise floor", () => {
    const soft = conditionPeak(0.05, SPEAK_TUNING);
    const louder = conditionPeak(0.1, SPEAK_TUNING);
    expect(soft).toBeGreaterThan(0);
    expect(louder).toBeGreaterThan(soft);
  });

  it("reads silence, noise and broken values as zero", () => {
    expect(conditionPeak(0, SPEAK_TUNING)).toBe(0);
    expect(conditionPeak(SPEAK_TUNING.noiseFloor, SPEAK_TUNING)).toBe(0);
    expect(conditionPeak(Number.NaN, LISTEN_TUNING)).toBe(0);
  });

  it("limits loud peaks softly", () => {
    expect(conditionPeak(1, SPEAK_TUNING)).toBeLessThan(1.1);
    expect(conditionPeak(1, SPEAK_TUNING)).toBeGreaterThan(conditionPeak(0.5, SPEAK_TUNING));
  });
});

describe("LevelEnvelope", () => {
  it("rises with a voice and falls back to rest after it", () => {
    const envelope = new LevelEnvelope(SPEAK_TUNING);
    envelope.step(0);
    let t = run(envelope, 0.3, 0, 0.5);
    expect(envelope.env).toBeGreaterThan(0.3);
    expect(envelope.presence).toBeGreaterThan(0.5);
    t = run(envelope, 0, t, 3);
    expect(envelope.env).toBe(0);
    expect(envelope.presence).toBeLessThan(0.05);
  });

  it("smooths: one frame does not jump to the target", () => {
    const envelope = new LevelEnvelope(LISTEN_TUNING);
    envelope.step(0);
    envelope.feed(1);
    envelope.step(1 / 30);
    expect(envelope.env).toBeGreaterThan(0);
    expect(envelope.env).toBeLessThan(conditionPeak(1, LISTEN_TUNING));
  });

  it("reads the past back from its history", () => {
    const envelope = new LevelEnvelope(SPEAK_TUNING);
    envelope.step(0);
    const t = run(envelope, 0.4, 0, 0.5);
    run(envelope, 0, t, 0.5);
    expect(envelope.sampleAt(t)).toBeGreaterThan(envelope.env);
    expect(envelope.sampleAt(-1)).toBe(0);
  });
});
