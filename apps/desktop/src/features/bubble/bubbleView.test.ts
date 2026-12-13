import { describe, expect, it } from "vitest";
import { bubbleTone, bubbleView } from "./bubbleView";

describe("bubbleView", () => {
  it("follows the main window's view", () => {
    expect(bubbleView({ kind: "off" })).toEqual({ kind: "off" });
    expect(bubbleView({ kind: "needsLanguages" })).toEqual({ kind: "blocked", reason: "languages" });
    expect(bubbleView({ kind: "impossible", cause: "key", on: false })).toEqual({
      kind: "blocked",
      reason: "impossible",
      cause: "key",
    });
    expect(bubbleView({ kind: "outboundOff" })).toEqual({ kind: "outboundOff" });
    expect(bubbleView({ kind: "live", connection: "ok", retry: null })).toEqual({ kind: "live" });
    expect(bubbleView({ kind: "live", connection: "weak", retry: null })).toEqual({ kind: "weak" });
    expect(bubbleView({ kind: "live", connection: "connecting", retry: "internet" })).toEqual({
      kind: "connecting",
    });
  });

  it("tints the bubble by state", () => {
    expect(bubbleTone({ kind: "off" })).toBe("");
    expect(bubbleTone({ kind: "live" })).toBe("actif");
    expect(bubbleTone({ kind: "weak" })).toBe("faible");
    expect(bubbleTone({ kind: "blocked", reason: "impossible", cause: "internet" })).toBe(
      "erreur",
    );
    expect(bubbleTone({ kind: "blocked", reason: "languages" })).toBe("");
  });
});
