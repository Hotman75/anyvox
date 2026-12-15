import { describe, expect, it } from "vitest";
import type { EnvelopeBatch } from "../../ipc/types";
import { ThreadCanvas } from "./threadCanvas";

const batch = (captured: number, played: number): EnvelopeBatch => ({
  firstSeq: 0,
  captured: [captured],
  sent: [captured],
  played: [played],
  gap: [false],
});

describe("ThreadCanvas", () => {
  it("rests until sound comes, and again after it stops", () => {
    const threads = new ThreadCanvas(document.createElement("canvas"), ["inbound"]);
    expect(threads.resting).toBe(true);
    threads.feed("outbound", batch(200, 200));
    expect(threads.resting).toBe(true);
    threads.feed("inbound", batch(0, 200));
    expect(threads.resting).toBe(false);
    for (let now = 0; now < 200; now += 16) threads.draw(now, true);
    threads.silence();
    expect(threads.resting).toBe(false);
    for (let now = 200; now < 2000; now += 16) threads.draw(now, true);
    expect(threads.resting).toBe(true);
  });

  it("rises smoothly again after a long rest", () => {
    const threads = new ThreadCanvas(document.createElement("canvas"), ["inbound"]);
    threads.draw(0, true);
    threads.feed("inbound", batch(255, 255));
    // First frame after ten quiet seconds: nothing has jumped yet.
    threads.draw(10_000, true);
    threads.silence();
    threads.draw(10_001, true);
    expect(threads.resting).toBe(true);
  });

  it("goes straight to the level without animation", () => {
    const threads = new ThreadCanvas(document.createElement("canvas"), ["inbound"]);
    threads.feed("inbound", batch(200, 0));
    threads.draw(0, false);
    threads.silence();
    threads.draw(1, false);
    expect(threads.resting).toBe(true);
  });
});
