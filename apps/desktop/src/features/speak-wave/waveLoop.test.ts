import { describe, expect, it } from "vitest";
import { type LoopClock, WaveLoop } from "./waveLoop";

/** Manual clock: frames every 16 ms, timers at their due time. */
class FakeClock implements LoopClock {
  time = 0;
  private next = 1;
  private frames = new Map<number, () => void>();
  private timers = new Map<number, { at: number; callback: () => void }>();

  now = () => this.time;
  requestFrame = (callback: () => void) => {
    const id = this.next++;
    this.frames.set(id, callback);
    return id;
  };
  cancelFrame = (id: number) => void this.frames.delete(id);
  setTimer = (callback: () => void, ms: number) => {
    const id = this.next++;
    this.timers.set(id, { at: this.time + ms, callback });
    return id;
  };
  clearTimer = (id: number) => void this.timers.delete(id);

  /** Advances by `ms`, 16 ms at a time, running what falls due. */
  advance(ms: number): void {
    const end = this.time + ms;
    while (this.time < end) {
      this.time = Math.min(end, this.time + 16);
      const frames = [...this.frames.values()];
      this.frames.clear();
      for (const callback of frames) callback();
      for (const [id, timer] of [...this.timers]) {
        if (timer.at <= this.time) {
          this.timers.delete(id);
          timer.callback();
        }
      }
    }
  }
}

const OPTIONS = { idleAfterMs: 1_000, idleIntervalMs: 200 };

function setup() {
  const clock = new FakeClock();
  let draws = 0;
  const loop = new WaveLoop(() => draws++, clock, OPTIONS);
  return { clock, loop, draws: () => draws };
}

describe("WaveLoop", () => {
  it("draws at the display rate, then slows down after a silence", () => {
    const { clock, loop, draws } = setup();
    loop.start();
    clock.advance(800);
    expect(loop.slowed).toBe(false);
    expect(draws()).toBe(50);
    clock.advance(400);
    expect(loop.slowed).toBe(true);
    const before = draws();
    clock.advance(1_000);
    expect(draws() - before).toBeLessThanOrEqual(5);
    expect(draws() - before).toBeGreaterThan(0);
  });

  it("stays fast while levels are heard", () => {
    const { clock, loop } = setup();
    loop.start();
    for (let i = 0; i < 20; i++) {
      clock.advance(300);
      loop.levels(true);
    }
    expect(loop.slowed).toBe(false);
    loop.levels(false);
    clock.advance(1_200);
    expect(loop.slowed).toBe(true);
  });

  it("resumes at the display rate on the next level", () => {
    const { clock, loop, draws } = setup();
    loop.start();
    clock.advance(2_000);
    expect(loop.slowed).toBe(true);
    loop.levels(true);
    expect(loop.slowed).toBe(false);
    const before = draws();
    clock.advance(160);
    expect(draws() - before).toBe(10);
  });

  it("draws nothing once stopped", () => {
    const { clock, loop, draws } = setup();
    loop.start();
    clock.advance(100);
    loop.stop();
    const before = draws();
    clock.advance(3_000);
    loop.levels(true);
    clock.advance(100);
    expect(draws()).toBe(before);
  });
});
