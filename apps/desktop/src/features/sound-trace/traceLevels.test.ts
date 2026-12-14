import { describe, expect, it } from "vitest";
import { TraceHistory } from "./traceHistory";
import { crestOf, gapIn, heightOf, rmsOf } from "./traceLevels";

function history(levels: number[], gaps: boolean[] = levels.map(() => false)): TraceHistory {
  const h = new TraceHistory(64);
  h.apply({ firstSeq: 0, captured: levels, sent: levels, played: levels, gap: gaps });
  return h;
}

describe("trace levels", () => {
  it("reads heights on the dB scale", () => {
    expect(heightOf(0)).toBe(0);
    expect(heightOf(255)).toBe(1);
    expect(heightOf(170)).toBeCloseTo(2 / 3);
  });

  it("gives the loudest window as the crest", () => {
    const h = history([10, 200, 50]);
    expect(crestOf(h, "played", 0, 3)).toBeCloseTo(200 / 255);
  });

  it("keeps the RMS under the crest of a single loud window", () => {
    const h = history([0, 0, 255, 0, 0]);
    const rms = rmsOf(h, "played", 2, 1);
    expect(rms).toBeGreaterThan(0);
    expect(rms).toBeLessThan(crestOf(h, "played", 2, 1));
  });

  it("equals the crest on a steady sound", () => {
    const h = history([170, 170, 170, 170, 170, 170, 170]);
    expect(rmsOf(h, "played", 3, 1)).toBeCloseTo(crestOf(h, "played", 3, 1));
  });

  it("finds a gap in a run of windows", () => {
    const h = history([0, 0, 0], [false, false, true]);
    expect(gapIn(h, 0, 2)).toBe(false);
    expect(gapIn(h, 1, 2)).toBe(true);
  });
});
