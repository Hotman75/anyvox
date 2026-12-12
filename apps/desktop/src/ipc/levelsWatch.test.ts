import { describe, expect, it } from "vitest";
import { calls, listenMock } from "../test/tauri";
import { watchLevels } from "./levelsWatch";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("watchLevels", () => {
  it("asks for level frames once for several waves, and stops after the last", async () => {
    listenMock.mockImplementation(() => Promise.resolve(() => {}));
    const first = watchLevels(() => {});
    const second = watchLevels(() => {});
    await flush();
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }]);

    first();
    first();
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }]);
    second();
    expect(calls("set_levels_subscribed")).toEqual([
      { subscribed: true },
      { subscribed: false },
    ]);
  });

  it("stops listening when stopped before the channel was ready", async () => {
    let unlistened = 0;
    listenMock.mockImplementation(() =>
      Promise.resolve(() => {
        unlistened += 1;
      }),
    );
    const stop = watchLevels(() => {});
    stop();
    await flush();
    expect(unlistened).toBe(1);
  });
});
