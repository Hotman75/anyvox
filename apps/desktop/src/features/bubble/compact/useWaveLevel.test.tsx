import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EnvelopeHandler } from "../../../ipc/envelopeWatch";
import { CompactWave } from "./CompactWave";

let handler: EnvelopeHandler | null = null;
const stop = vi.fn();
vi.mock("../../../ipc/envelopeWatch", () => ({
  watchEnvelopes: (h: EnvelopeHandler) => {
    handler = h;
    return stop;
  },
}));

const calm = (matches: boolean) =>
  vi.stubGlobal("matchMedia", () => ({ matches }) as MediaQueryList);

const sound = (byte: number, direction: "inbound" | "outbound" = "inbound") =>
  act(() =>
    handler!(
      direction,
      { captured: [byte], played: [] } as unknown as Parameters<EnvelopeHandler>[1],
      false,
    ),
  );

const level = (root: HTMLElement) =>
  Number(root.querySelector("svg")!.style.getPropertyValue("--niveau"));

describe("CompactWave", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    calm(false);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    stop.mockClear();
    handler = null;
  });

  it("swells with the sound and settles once it is over", () => {
    const { container, unmount } = render(<CompactWave live />);
    sound(240);
    act(() => void vi.advanceTimersByTime(200));
    expect(level(container)).toBeGreaterThan(0.5);
    act(() => void vi.advanceTimersByTime(3000));
    expect(level(container)).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
    unmount();
    expect(stop).toHaveBeenCalledTimes(1);
  });

  it("forgets a direction that went quiet while the other goes on", () => {
    const { container } = render(<CompactWave live />);
    sound(240, "outbound");
    for (let i = 0; i < 20; i++) {
      sound(0, "inbound");
      act(() => void vi.advanceTimersByTime(100));
    }
    expect(level(container)).toBe(0);
  });

  it("asks for no sound while ready, nor under reduced motion", () => {
    render(<CompactWave live={false} />);
    expect(handler).toBeNull();
    calm(true);
    render(<CompactWave live />);
    expect(handler).toBeNull();
  });
});
