import { describe, expect, it } from "vitest";
import { calls, listenMock } from "../test/tauri";
import { watchEnvelopes } from "./envelopeWatch";
import type { DirectionEnvelope, Direction, EnvelopeBatch, Levels } from "./types";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

/** Captures the handler of each channel. */
function channels() {
  const handlers = new Map<string, (e: { payload: unknown }) => void>();
  listenMock.mockImplementation((name, handler) => {
    handlers.set(name, handler as (e: { payload: unknown }) => void);
    return Promise.resolve(() => {});
  });
  return {
    levels: (payload: Levels) => handlers.get("engine:levels")?.({ payload }),
    envelope: (payload: DirectionEnvelope) => handlers.get("engine:envelope")?.({ payload }),
  };
}

const LEVELS: Levels = {
  outbound: { inputPeak: 1, outputPeak: 0 },
  inbound: { inputPeak: 0, outputPeak: 1 },
};

const BATCH: EnvelopeBatch = { firstSeq: 7, captured: [9], sent: [4], played: [2], gap: [true] };

describe("watchEnvelopes", () => {
  it("makes windows from the level frames until real batches come", async () => {
    const send = channels();
    const got: [Direction, EnvelopeBatch, boolean][] = [];
    const stop = watchEnvelopes((d, b, r) => got.push([d, b, r]), () => 100);
    await flush();
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }]);

    send.levels(LEVELS);
    expect(got.map(([d, b, r]) => [d, b.firstSeq, b.captured[0], r])).toEqual([
      ["outbound", 5, 255, false],
      ["inbound", 5, 0, false],
    ]);

    got.length = 0;
    send.envelope({ direction: "outbound", batch: BATCH });
    send.envelope({ direction: "outbound", batch: BATCH });
    send.levels(LEVELS);
    expect(got.map(([d, b, r]) => [d, b === BATCH, r])).toEqual([
      ["outbound", true, true],
      ["outbound", true, false],
      ["inbound", false, false],
    ]);

    stop();
    got.length = 0;
    send.levels(LEVELS);
    expect(got).toEqual([]);
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }, { subscribed: false }]);
  });
});
