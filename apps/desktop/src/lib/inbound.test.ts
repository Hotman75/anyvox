import { describe, expect, it } from "vitest";
import { snapshot } from "../test/snapshot";
import { inboundIssue, inboundReady } from "./inbound";

describe("inbound", () => {
  it("asks for a call application first", () => {
    expect(inboundIssue(snapshot())).toBe("noApp");
    expect(inboundReady(snapshot())).toBe(false);
  });

  it("is ready once an application is chosen", () => {
    const s = snapshot((s) => (s.settings.callApp = "app-1"));
    expect(inboundIssue(s)).toBeNull();
    expect(inboundReady(s)).toBe(true);
  });

  it("tells when Windows cannot capture one application", () => {
    const s = snapshot((s) => {
      s.devices.appCaptureSupported = false;
      s.settings.callApp = "app-1";
    });
    expect(inboundIssue(s)).toBe("unsupported");
    expect(inboundReady(s)).toBe(false);
  });

  it("says nothing when the other person's voice is not to be translated", () => {
    const s = snapshot((s) => (s.settings.inboundEnabled = false));
    expect(inboundIssue(s)).toBeNull();
    expect(inboundReady(s)).toBe(false);
  });
});
