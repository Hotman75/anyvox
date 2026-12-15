import { describe, expect, it } from "vitest";
import { CALL_MINE, CALL_OTHER, LISTEN_ONLY, laneInput } from "../test/assembly";
import { snapshot } from "../test/snapshot";
import { laneInputOf, laneView } from "./laneView";

describe("laneView", () => {
  it("is absent when the assembly does not run the lane", () => {
    expect(laneView("listen", CALL_MINE, laneInput()).kind).toBe("absent");
    expect(laneView("voice", CALL_OTHER, laneInput()).kind).toBe("absent");
  });

  it("tells what is missing before starting", () => {
    expect(laneView("voice", CALL_MINE, laneInput((i) => (i.apiKeyPresent = false)))).toEqual({
      kind: "impossible",
      cause: "noKey",
      on: false,
    });
    expect(laneView("voice", CALL_MINE, laneInput((i) => (i.hasLanguages = false))).kind).toBe(
      "needsLanguages",
    );
    expect(laneView("listen", LISTEN_ONLY, laneInput()).kind).toBe("needsApp");
    expect(laneView("listen", CALL_OTHER, laneInput()).kind).toBe("off");
    expect(laneView("voice", CALL_MINE, laneInput()).kind).toBe("off");
  });

  it("flags a listen lane Windows cannot capture", () => {
    expect(
      laneView("listen", CALL_OTHER, laneInput((i) => (i.appCaptureSupported = false))).kind,
    ).toBe("unsupported");
  });

  it("reads each lane on its own direction", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.outbound.state = { name: "streaming", blockCause: null };
      i.inbound.state = { name: "connecting", blockCause: null };
    });
    expect(laneView("voice", CALL_MINE, on)).toEqual({ kind: "live", connection: "ok", retry: null });
    expect(laneView("listen", CALL_OTHER, on)).toEqual({
      kind: "live",
      connection: "connecting",
      retry: null,
    });
  });

  it("keeps the retry cause and the weak state", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.outbound.state = { name: "backoff", blockCause: null };
      i.outbound.lastError = "network";
      i.inbound.state = { name: "streaming", blockCause: null };
      i.inbound.connection = { quality: "weak", cause: null };
    });
    expect(laneView("voice", CALL_MINE, on)).toMatchObject({ kind: "live", retry: "internet" });
    expect(laneView("listen", CALL_OTHER, on)).toMatchObject({ kind: "live", connection: "slow" });
  });

  it("treats the original voice playing while waiting as weak (voice only)", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.outbound.output = "original";
      i.inbound.output = "original";
    });
    expect(laneView("voice", CALL_MINE, on)).toMatchObject({ connection: "original" });
    expect(laneView("listen", CALL_OTHER, on)).toMatchObject({ connection: "connecting" });
  });

  it("shows the cause of an unavailable or blocked lane", () => {
    const down = laneInput((i) => {
      i.translationEnabled = true;
      i.inbound.connection = { quality: "unavailable", cause: "no_internet" };
      i.outbound.state = { name: "blocked", blockCause: "quota" };
    });
    expect(laneView("listen", CALL_OTHER, down)).toEqual({
      kind: "impossible",
      cause: "internet",
      on: true,
    });
    expect(laneView("voice", CALL_MINE, down)).toEqual({
      kind: "impossible",
      cause: "quota",
      on: true,
    });
  });

  it("reads its input from the snapshot", () => {
    const input = laneInputOf(
      snapshot((s) => {
        s.settings.languages = null;
        s.devices.appCaptureSupported = false;
      }),
    );
    expect(input).toMatchObject({
      translationEnabled: false,
      apiKeyPresent: true,
      hasLanguages: false,
      appCaptureSupported: false,
    });
  });
});
