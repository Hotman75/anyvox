import { describe, expect, it } from "vitest";
import { type Bundle, columns, threadLines } from "./threadShape";

const bundle: Bundle = {
  width: 240,
  height: 38,
  threads: 4,
  level: 1,
  phase: 0,
  time: 0,
  margin: 3,
};
const xs = columns(240, 2);

describe("threadLines", () => {
  it("holds every thread at both ends", () => {
    for (const line of threadLines(bundle, xs)) {
      expect(line[0]).toBeCloseTo(19);
      expect(line.at(-1)).toBeCloseTo(19);
    }
  });

  it("stays inside the canvas at full level, at any time", () => {
    for (const time of [0, 1, 2.5, 4]) {
      for (const y of threadLines({ ...bundle, time }, xs).flat()) {
        expect(y).toBeGreaterThanOrEqual(3);
        expect(y).toBeLessThanOrEqual(35);
      }
    }
  });

  it("grows with the level and is flat at rest", () => {
    const reach = (level: number) =>
      Math.max(...threadLines({ ...bundle, level }, xs).flat().map((y) => Math.abs(y - 19)));
    expect(reach(0)).toBe(0);
    expect(reach(0.5)).toBeCloseTo(reach(1) / 2);
    expect(reach(1)).toBeGreaterThan(12);
  });
});
