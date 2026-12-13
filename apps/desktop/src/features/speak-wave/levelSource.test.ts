import { describe, expect, it } from "vitest";
import type { Levels } from "../../ipc/types";
import { peakFor } from "./levelSource";

describe("peakFor", () => {
  it("reads the microphone for I speak and the translation for I listen", () => {
    const levels: Levels = {
      outbound: { inputPeak: 0.4, outputPeak: 0.2 },
      inbound: { inputPeak: 0.3, outputPeak: 0.6 },
    };
    expect(peakFor(levels, "speak")).toBe(0.4);
    expect(peakFor(levels, "listen")).toBe(0.6);
  });

  it("moves I listen as soon as the other person speaks, before any translation", () => {
    const levels: Levels = {
      outbound: { inputPeak: 0, outputPeak: 0 },
      inbound: { inputPeak: 0.5, outputPeak: 0 },
    };
    expect(peakFor(levels, "listen")).toBe(0.5);
  });
});
