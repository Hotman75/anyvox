import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { calls } from "../../test/tauri";
import { GlassThreads } from "./GlassThreads";

describe("GlassThreads", () => {
  it("renders a canvas with its props and asks for sound frames while shown", () => {
    const { container, unmount } = render(
      <GlassThreads directions={["outbound", "inbound"]} className="x" aria-label="a" />,
    );
    const canvas = container.querySelector("canvas");
    expect(canvas?.className).toBe("x");
    expect(canvas?.getAttribute("aria-label")).toBe("a");
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }]);
    unmount();
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }, { subscribed: false }]);
  });
});
