import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EnvelopeBatch } from "../../ipc/types";
import { GlassThreads } from "./GlassThreads";

type Handler = (direction: string, batch: EnvelopeBatch, restart: boolean) => void;
const source = vi.hoisted(() => ({ send: null as unknown, stopped: 0 }));
vi.mock("../../ipc/envelopeWatch", () => ({
  watchEnvelopes: (handler: unknown) => {
    source.send = handler;
    return () => void source.stopped++;
  },
}));

const sound = (level: number) =>
  act(() =>
    (source.send as Handler)(
      "inbound",
      { firstSeq: 0, captured: [level], sent: [level], played: [level], gap: [false] },
      false,
    ),
  );

describe("useGlassThreads", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("animates only while there is sound, and stops when unmounted", () => {
    const { unmount } = render(<GlassThreads directions={["inbound"]} />);
    const frames = vi.spyOn(window, "requestAnimationFrame");
    sound(0);
    expect(frames).not.toHaveBeenCalled();

    sound(200);
    expect(frames).toHaveBeenCalled();
    // No more batches: back to rest, then no more frames.
    vi.advanceTimersByTime(3000);
    frames.mockClear();
    vi.advanceTimersByTime(1000);
    expect(frames).not.toHaveBeenCalled();

    sound(200);
    expect(frames).toHaveBeenCalled();
    unmount();
    expect(source.stopped).toBe(1);
    expect(vi.getTimerCount()).toBe(0);
  });
});
