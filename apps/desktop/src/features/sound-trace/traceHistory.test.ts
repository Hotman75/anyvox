import { describe, expect, it } from "vitest";
import type { EnvelopeBatch } from "../../ipc/types";
import { TraceHistory, windowsFor } from "./traceHistory";

function batch(firstSeq: number, levels: number[], gap: boolean[] = levels.map(() => false)): EnvelopeBatch {
  return { firstSeq, captured: levels, sent: levels.map((l) => l / 2), played: levels, gap };
}

describe("TraceHistory", () => {
  it("holds 6 s and 3 s as 300 and 150 windows", () => {
    expect(windowsFor(6)).toBe(300);
    expect(windowsFor(3)).toBe(150);
  });

  it("reads windows by number, missing ones as empty", () => {
    const history = new TraceHistory(10);
    expect(history.newestSeq).toBeNull();
    history.apply(batch(100, [200, 100], [false, true]));
    history.apply(batch(104, [50]));
    expect(history.newestSeq).toBe(104);
    expect(history.level("captured", 100)).toBe(200);
    expect(history.level("sent", 100)).toBe(100);
    expect(history.gap(101)).toBe(true);
    expect(history.has(102)).toBe(false);
    expect(history.level("played", 102)).toBe(0);
    expect(history.gap(102)).toBe(false);
  });

  it("replaces a window sent again", () => {
    const history = new TraceHistory(10);
    history.apply(batch(5, [10, 20, 30]));
    history.apply(batch(6, [99], [true]));
    expect(history.level("captured", 6)).toBe(99);
    expect(history.gap(6)).toBe(true);
    expect(history.newestSeq).toBe(7);
  });

  it("forgets windows older than its capacity", () => {
    const history = new TraceHistory(4);
    history.apply(batch(0, [1, 2, 3, 4, 5, 6]));
    expect(history.has(1)).toBe(false);
    expect(history.level("captured", 2)).toBe(3);
    history.apply(batch(1, [77, 88]));
    expect(history.has(1)).toBe(false);
    expect(history.level("captured", 2)).toBe(88);
    expect(history.level("captured", 4)).toBe(5);
  });

  it("starts again when the numbering restarts far behind", () => {
    const history = new TraceHistory(4);
    history.apply(batch(1_000, [1]));
    history.apply(batch(3, [8]));
    expect(history.newestSeq).toBe(3);
    expect(history.has(1_000)).toBe(false);
  });

  it("reads broken levels as silence", () => {
    const history = new TraceHistory(4);
    history.apply({ firstSeq: 0, captured: [Number.NaN], sent: [-3], played: [900], gap: [false] });
    expect(history.level("captured", 0)).toBe(0);
    expect(history.level("sent", 0)).toBe(0);
    expect(history.level("played", 0)).toBe(255);
  });
});
