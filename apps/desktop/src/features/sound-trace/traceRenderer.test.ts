import { describe, expect, it } from "vitest";
import type { EnvelopeBatch } from "../../ipc/types";
import { TraceHistory } from "./traceHistory";
import type { TracePalette } from "./tracePalette";
import { bandsOf, drawTraces, forEachColumn } from "./traceRenderer";

const PALETTE: TracePalette = {
  originalCrest: "oc",
  originalBody: "ob",
  playedCrest: "pc",
  playedBody: "pb",
  ghost: "ghost",
  gapSoft: "gs",
  gapMark: "gm",
};

/** Records the rectangles filled, with their colour. */
function recorder() {
  const rects: { style: string; x: number; y: number; w: number; h: number }[] = [];
  const ctx = {
    fillStyle: "",
    save() {},
    restore() {},
    fillRect(x: number, y: number, w: number, h: number) {
      rects.push({ style: ctx.fillStyle, x, y, w, h });
    },
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, rects };
}

function filled(batch: Partial<EnvelopeBatch> & { firstSeq: number }, size: number): TraceHistory {
  const zero = Array<number>(size).fill(0);
  const history = new TraceHistory(100);
  history.apply({
    captured: zero,
    sent: zero,
    played: zero,
    gap: Array<boolean>(size).fill(false),
    ...batch,
  });
  return history;
}

describe("forEachColumn", () => {
  it("gives one column per window when they are wide enough", () => {
    const seen: [number, number, number][] = [];
    forEachColumn(100, 10, 10, { from: 0, count: 0, x: 0, width: 0 }, (c) =>
      seen.push([c.from, c.x, c.width]),
    );
    expect(seen).toHaveLength(10);
    expect(seen[0]).toEqual([0, 0, 10]);
    expect(seen[9]).toEqual([9, 90, 10]);
  });

  it("groups windows narrower than a pixel, aligned on their numbers", () => {
    const seen: [number, number][] = [];
    forEachColumn(50, 150, 151, { from: 0, count: 0, x: 0, width: 0 }, (c) =>
      seen.push([c.from, c.count]),
    );
    expect(seen.every(([from, count]) => count === 3 && from % 3 === 0)).toBe(true);
  });
});

describe("drawTraces", () => {
  it("draws the sent sound on top and the played translation below", () => {
    const { ctx, rects } = recorder();
    const history = filled({ firstSeq: 0, sent: [255, 0], captured: [255, 0], played: [0, 255] }, 2);
    drawTraces(ctx, 20, 40, [{ history, palette: PALETTE, end: 2 }], 2);
    const { original, played } = bandsOf(40);
    const body = rects.filter((r) => r.style === "ob" && r.h > 0);
    // The RMS spreads a little to the next window, under the loud one.
    expect(body[0]!.x).toBe(0);
    expect(body[0]!.y + body[0]!.h / 2).toBeCloseTo(original.mid);
    expect(body.every((r) => r.h <= body[0]!.h)).toBe(true);
    const translation = rects.filter((r) => r.style === "pb" && r.h > 0);
    expect(translation[0]!.y + translation[0]!.h / 2).toBeCloseTo(played.mid);
    expect(translation.some((r) => r.x === 10)).toBe(true);
  });

  it("shows sound captured but not sent as a ghost only", () => {
    const { ctx, rects } = recorder();
    const history = filled({ firstSeq: 0, captured: [200, 200], sent: [200, 0] }, 2);
    drawTraces(ctx, 20, 40, [{ history, palette: PALETTE, end: 2 }], 2);
    const ghosts = rects.filter((r) => r.style === "ghost" && r.y > 0 && r.w < 20);
    expect(ghosts.length).toBe(2);
    expect(ghosts.every((r) => r.x === 10)).toBe(true);
  });

  it("marks translation gaps", () => {
    const { ctx, rects } = recorder();
    const history = filled({ firstSeq: 0, gap: [false, true, false] }, 3);
    drawTraces(ctx, 30, 40, [{ history, palette: PALETTE, end: 3 }], 3);
    expect(rects.filter((r) => r.style === "gs").map((r) => r.x)).toEqual([10]);
    expect(rects.filter((r) => r.style === "gm").map((r) => r.x)).toEqual([10]);
  });

  it("draws nothing but the rest lines in silence", () => {
    const { ctx, rects } = recorder();
    drawTraces(ctx, 30, 40, [{ history: new TraceHistory(10), palette: PALETTE, end: 0 }], 3);
    expect(rects.map((r) => r.style)).toEqual(["ghost", "ghost"]);
  });
});
