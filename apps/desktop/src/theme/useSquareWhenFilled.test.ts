import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useSquareWhenFilled } from "./useSquareWhenFilled";

const filled = () => document.documentElement.classList.contains("win-filled");

function resizeTo(width: number, height: number) {
  vi.stubGlobal("innerWidth", width);
  vi.stubGlobal("innerHeight", height);
  act(() => void window.dispatchEvent(new Event("resize")));
}

describe("useSquareWhenFilled", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("squares the corners only while the window covers the screen", () => {
    vi.stubGlobal("screen", { availWidth: 1920, availHeight: 1040 });
    const { unmount } = renderHook(() => useSquareWhenFilled());
    resizeTo(360, 520);
    expect(filled()).toBe(false);
    resizeTo(1920, 1040);
    expect(filled()).toBe(true);
    resizeTo(960, 1040);
    expect(filled()).toBe(false);
    // One pixel left for a hidden taskbar.
    resizeTo(1920, 1039);
    expect(filled()).toBe(true);
    unmount();
    expect(filled()).toBe(false);
  });
});
