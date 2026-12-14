import { describe, expect, it } from "vitest";
import { panelPlacement } from "./panelPlacement";

describe("panelPlacement", () => {
  it("opens under the bubble when it fits there", () => {
    expect(panelPlacement({ above: 800, below: 400 }, 330)).toBe("below");
    expect(panelPlacement({ above: 0, below: 330 }, 330)).toBe("below");
  });

  it("opens above when there is no room under", () => {
    expect(panelPlacement({ above: 800, below: 60 }, 330)).toBe("above");
  });

  it("takes the roomier side when it fits on neither", () => {
    expect(panelPlacement({ above: 200, below: 100 }, 330)).toBe("above");
    expect(panelPlacement({ above: 100, below: 200 }, 330)).toBe("below");
  });

  it("opens under when the room is unknown", () => {
    expect(panelPlacement(null, 330)).toBe("below");
    expect(panelPlacement(undefined, 330)).toBe("below");
  });
});
