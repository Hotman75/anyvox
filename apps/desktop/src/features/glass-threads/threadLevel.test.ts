import { describe, expect, it } from "vitest";
import { heightOf, recentHeight, ThreadLevel } from "./threadLevel";

describe("heightOf", () => {
  it("keeps silence and background hiss at rest", () => {
    expect(heightOf(0)).toBe(0);
    expect(heightOf(Number.NaN)).toBe(0);
    // About -38 dBFS.
    expect(heightOf(92)).toBe(0);
  });

  it("rises with the level, up to 1", () => {
    const heights = [110, 150, 200, 255].map(heightOf);
    expect([...heights].sort((a, b) => a - b)).toEqual(heights);
    expect(heights[0]).toBeGreaterThan(0);
    expect(heights[3]).toBe(1);
  });
});

describe("recentHeight", () => {
  it("takes the loudest of the newest windows only", () => {
    expect(recentHeight([255, 0, 0, 0])).toBe(0);
    expect(recentHeight([0, 200, 0, 0])).toBe(heightOf(200));
    expect(recentHeight([])).toBe(0);
  });
});

describe("ThreadLevel", () => {
  it("rises faster than it falls, and comes back to exactly 0", () => {
    const level = new ThreadLevel();
    level.target = 1;
    level.advance(32);
    const up = level.value;
    expect(up).toBeCloseTo(1 - Math.exp(-1));
    level.settle();
    level.target = 0;
    level.advance(32);
    expect(1 - level.value).toBeLessThan(up);
    for (let i = 0; i < 100; i++) level.advance(16);
    expect(level.value).toBe(0);
  });
});
