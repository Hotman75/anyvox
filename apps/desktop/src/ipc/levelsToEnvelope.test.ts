import { describe, expect, it } from "vitest";
import { levelByte, LevelsWindower } from "./levelsToEnvelope";
import type { Levels } from "./types";

const levels = (outIn: number, outOut: number, inIn: number, inOut: number): Levels => ({
  outbound: { inputPeak: outIn, outputPeak: outOut },
  inbound: { inputPeak: inIn, outputPeak: inOut },
});

describe("levelByte", () => {
  it("maps -60..0 dBFS onto 0..255", () => {
    expect(levelByte(1)).toBe(255);
    expect(levelByte(0.1)).toBe(170);
    expect(levelByte(0.001)).toBe(0);
    expect(levelByte(0)).toBe(0);
    expect(levelByte(Number.NaN)).toBe(0);
    expect(levelByte(2)).toBe(255);
  });
});

describe("LevelsWindower", () => {
  it("fills the windows since the last frame with the frame's levels", () => {
    const windower = new LevelsWindower();
    const first = windower.frame(levels(1, 0.1, 0, 1), 1_000);
    expect(first.outbound).toEqual({
      firstSeq: 50,
      captured: [255],
      sent: [255],
      played: [170],
      gap: [false],
    });
    expect(first.inbound.played).toEqual([255]);
    const next = windower.frame(levels(0, 0, 0, 0), 1_045);
    expect(next.outbound.firstSeq).toBe(51);
    expect(next.outbound.captured).toEqual([0, 0]);
  });

  it("sends a window again when two frames fall in it", () => {
    const windower = new LevelsWindower();
    windower.frame(levels(1, 0, 0, 0), 1_000);
    expect(windower.frame(levels(0.1, 0, 0, 0), 1_010).outbound.firstSeq).toBe(50);
  });

  it("leaves the windows of a pause missing", () => {
    const windower = new LevelsWindower();
    windower.frame(levels(1, 0, 0, 0), 1_000);
    const after = windower.frame(levels(1, 0, 0, 0), 3_000);
    expect(after.outbound.firstSeq).toBe(148);
    expect(after.outbound.captured).toHaveLength(3);
  });
});
