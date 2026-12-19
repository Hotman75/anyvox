import { describe, expect, it } from "vitest";
import type { ModeNote, ModeView } from "../../lib/modeView";
import { snapshot } from "../../test/snapshot";
import { bubbleNotice } from "./bubbleNotice";

const off = (notes: ModeNote[] = []): ModeView => ({ kind: "off", notes });
const live = (notes: ModeNote[] = []): ModeView => ({
  kind: "live",
  connection: "ok",
  retry: null,
  notes,
});

describe("bubbleNotice", () => {
  it("has nothing to tell when all goes well, or when the bubble tells it otherwise", () => {
    expect(bubbleNotice(snapshot(), off(), null)).toBeNull();
    expect(bubbleNotice(snapshot(), off(["listenWaitsForApp"]), "idle_stopped")).toBeNull();
    expect(bubbleNotice(snapshot(), off(), "recording_pending")).toBeNull();
  });

  it("tells a failing device first, as long as the engine does", () => {
    const on = snapshot((s) => {
      s.translationEnabled = true;
      s.inbound.lastError = "device_lost";
    });
    const told = { kind: "error", code: "device_lost" };
    expect(bubbleNotice(on, live(["listenWaitsForApp"]), null)).toEqual(told);
    // Over for the engine: the last error told no longer counts.
    const over = snapshot((s) => void (s.translationEnabled = true));
    expect(bubbleNotice(over, live(), "device_lost")).toBeNull();
    // A way that this mode does not translate.
    on.assembly.listen = null;
    expect(bubbleNotice(on, live(), null)).toBeNull();
    // Not started because of it.
    expect(bubbleNotice(snapshot(), off(), "device_lost")).toEqual(told);
  });

  it("tells an old Windows before starting only, a missing app always", () => {
    const unsupported = { kind: "note", note: "listenUnsupported" };
    expect(bubbleNotice(snapshot(), off(["listenUnsupported"]), null)).toEqual(unsupported);
    expect(bubbleNotice(snapshot(), live(["listenUnsupported"]), null)).toBeNull();
    const waits = { kind: "note", note: "listenWaitsForApp" };
    expect(bubbleNotice(snapshot(), off(["listenWaitsForApp"]), null)).toEqual(waits);
    expect(bubbleNotice(snapshot(), live(["listenWaitsForApp"]), null)).toEqual(waits);
  });
});
