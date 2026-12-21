import { describe, expect, it } from "vitest";
import type { ModeView } from "../../lib/modeView";
import { bubbleTone, bubbleView } from "./bubbleView";

describe("bubbleView", () => {
  it("follows the main window's view", () => {
    expect(bubbleView({ kind: "off", notes: [] })).toEqual({ kind: "off" });
    const way = { direction: "inbound", language: "fr" } as const;
    const live = { kind: "live", connection: "ok", retry: null, notes: [] } as const;
    expect(bubbleView({ ...live, notes: [] }, false, way)).toEqual({ kind: "untranslated", way });
    expect(bubbleView({ ...live, notes: [], connection: "connecting" }, false, way)).toEqual({
      kind: "connecting",
    });
    expect(bubbleView({ kind: "needsLanguages" })).toEqual({ kind: "blocked", reason: "languages" });
    expect(bubbleView({ kind: "needsApp" })).toEqual({ kind: "blocked", reason: "app" });
    expect(bubbleView({ kind: "unsupported" })).toEqual({ kind: "blocked", reason: "unsupported" });
    expect(bubbleView({ kind: "impossible", cause: "key", on: false })).toEqual({
      kind: "blocked",
      reason: "impossible",
      cause: "key",
    });
    expect(bubbleView({ kind: "live", connection: "ok", retry: null, notes: [] })).toEqual({
      kind: "live",
    });
    expect(bubbleView({ kind: "live", connection: "slow", retry: null, notes: [] })).toEqual({
      kind: "weak",
      cause: "slow",
    });
    expect(
      bubbleView({ kind: "live", connection: "connecting", retry: "internet", notes: [] }),
    ).toEqual({ kind: "connecting" });
  });

  it("sends a waiting recording to the main window", () => {
    expect(bubbleView({ kind: "off", notes: [] }, true)).toEqual({
      kind: "blocked",
      reason: "recording",
    });
    expect(bubbleView({ kind: "live", connection: "ok", retry: null, notes: [] }, true)).toEqual({
      kind: "live",
    });
  });

  it("tints the bubble by state", () => {
    expect(bubbleTone({ kind: "off" })).toBe("");
    expect(bubbleTone({ kind: "live" })).toBe("actif");
    expect(bubbleTone({ kind: "weak", cause: "slow" })).toBe("faible");
    expect(bubbleTone({ kind: "blocked", reason: "impossible", cause: "internet" })).toBe(
      "erreur",
    );
    expect(bubbleTone({ kind: "blocked", reason: "languages" })).toBe("");
  });

  it("tells a pause, unless no sound is heard or sent", () => {
    const live: ModeView = { kind: "live", connection: "slow", retry: null, notes: [] };
    const way = { direction: "inbound", language: "fr" } as const;
    expect(bubbleView(live, false, way, null, true)).toEqual({ kind: "paused" });
    expect(bubbleTone({ kind: "paused" })).toBe("");
    const device = { kind: "error", code: "device_lost" } as const;
    expect(bubbleView(live, false, null, device, true)).toEqual({
      kind: "notice",
      notice: device,
      severe: true,
    });
    // Only while on.
    expect(bubbleView({ kind: "off", notes: [] }, false, null, null, true)).toEqual({ kind: "off" });
  });
});
