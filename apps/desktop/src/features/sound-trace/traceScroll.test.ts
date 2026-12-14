import { describe, expect, it } from "vitest";
import { SCROLL_LAG, TraceScroll } from "./traceScroll";

describe("TraceScroll", () => {
  it("runs at one window per 20 ms, behind the newest window and never past it", () => {
    const scroll = new TraceScroll();
    scroll.batch(100, 0);
    expect(scroll.position(0)).toBe(100 - SCROLL_LAG);
    expect(scroll.position(20)).toBeCloseTo(100 - SCROLL_LAG + 1);
    expect(scroll.position(1_000)).toBe(100);
  });

  it("keeps moving smoothly across batches", () => {
    const scroll = new TraceScroll();
    scroll.batch(100, 0);
    const before = scroll.position(50);
    scroll.batch(102.5, 50);
    expect(Math.abs(scroll.position(50) - before)).toBeLessThan(1);
  });

  it("jumps after a long drift, and starts afresh after a reset", () => {
    const scroll = new TraceScroll();
    scroll.batch(100, 0);
    scroll.batch(500, 10);
    expect(scroll.position(10)).toBe(500 - SCROLL_LAG);
    scroll.reset();
    scroll.batch(3, 20);
    expect(scroll.position(20)).toBe(3 - SCROLL_LAG);
  });
});
