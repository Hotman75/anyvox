import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { heightRequest } from "./heightRequest";

const fitMain = vi.hoisted(() => vi.fn());
vi.mock("../../ipc/window", () => ({ fitMain }));

describe("heightRequest", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    fitMain.mockResolvedValue(undefined);
  });
  afterEach(() => vi.useRealTimers());

  it("grows at once and shrinks a little later", () => {
    const request = heightRequest();
    request.ask(520);
    request.ask(700);
    expect(fitMain.mock.calls).toEqual([[520], [700]]);
    request.ask(520);
    expect(fitMain).toHaveBeenCalledTimes(2);
    vi.runAllTimers();
    expect(fitMain).toHaveBeenLastCalledWith(520);
    request.stop();
  });

  it("does not shrink for a message that only flickers", () => {
    const request = heightRequest();
    request.ask(700);
    request.ask(520);
    request.ask(700);
    vi.runAllTimers();
    expect(fitMain.mock.calls.every(([height]) => height === 700)).toBe(true);
    request.stop();
  });

  it("asks nothing more once stopped", () => {
    const request = heightRequest();
    request.ask(700);
    request.ask(520);
    request.stop();
    vi.runAllTimers();
    expect(fitMain).toHaveBeenCalledTimes(1);
  });
});
