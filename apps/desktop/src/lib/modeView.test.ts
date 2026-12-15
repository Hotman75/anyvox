import { describe, expect, it } from "vitest";
import { CALL_BOTH, CALL_MINE, CALL_OTHER, LISTEN_ONLY, laneInput } from "../test/assembly";
import { modeShowsError, modeView } from "./modeView";

describe("modeView", () => {
  it("waits for the app when the listen lane runs alone", () => {
    expect(modeView(LISTEN_ONLY, laneInput())).toEqual({ kind: "needsApp" });
    expect(modeView(LISTEN_ONLY, laneInput((i) => (i.appCaptureSupported = false)))).toEqual({
      kind: "unsupported",
    });
  });

  it("says Windows lacks support for the listen lane alone, even when on", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.appCaptureSupported = false;
    });
    expect(modeView(LISTEN_ONLY, on)).toEqual({ kind: "unsupported" });
  });

  it("lets the voice go and notes it when both lanes run without an app", () => {
    expect(modeView(CALL_BOTH, laneInput())).toEqual({ kind: "off", notes: ["listenWaitsForApp"] });
    expect(modeView(CALL_BOTH, laneInput((i) => (i.appCaptureSupported = false)))).toEqual({
      kind: "off",
      notes: ["listenUnsupported"],
    });
  });

  it("is simply off for a ready one-lane call", () => {
    expect(modeView(CALL_MINE, laneInput())).toEqual({ kind: "off", notes: [] });
    expect(modeView(CALL_OTHER, laneInput())).toEqual({ kind: "off", notes: [] });
  });

  it("puts the shared prerequisites first", () => {
    expect(modeView(CALL_BOTH, laneInput((i) => (i.hasLanguages = false)))).toEqual({
      kind: "needsLanguages",
    });
    expect(modeView(CALL_BOTH, laneInput((i) => (i.apiKeyPresent = false)))).toEqual({
      kind: "impossible",
      cause: "noKey",
      on: false,
    });
  });

  it("shows the worst connection of the lanes while on", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.outbound.state = { name: "streaming", blockCause: null };
      i.inbound.state = { name: "streaming", blockCause: null };
      i.inbound.connection = { quality: "weak", cause: null };
    });
    expect(modeView(CALL_OTHER, on)).toMatchObject({ kind: "live", connection: "slow" });
    expect(modeView({ ...CALL_BOTH, listen: { app: "meet", voiceOver: true } }, on)).toMatchObject({
      kind: "live",
      connection: "slow",
    });
    expect(modeView(CALL_MINE, on)).toMatchObject({ kind: "live", connection: "ok" });
  });

  it("shows a lane that cannot translate even when the other is fine", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.outbound.state = { name: "streaming", blockCause: null };
      i.inbound.state = { name: "blocked", blockCause: "keyRejected" };
    });
    expect(modeView({ ...CALL_BOTH, listen: { app: "meet", voiceOver: true } }, on)).toEqual({
      kind: "impossible",
      cause: "key",
      on: true,
    });
  });

  it("keeps the voice live with a note when the listen lane lacks Windows support", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.appCaptureSupported = false;
      i.outbound.state = { name: "streaming", blockCause: null };
    });
    expect(modeView(CALL_BOTH, on)).toEqual({
      kind: "live",
      connection: "ok",
      retry: null,
      notes: ["listenUnsupported"],
    });
  });

  it("knows which errors the view already tells", () => {
    expect(modeShowsError({ kind: "impossible", cause: "key", on: true }, "api_key_rejected")).toBe(
      true,
    );
    expect(
      modeShowsError({ kind: "live", connection: "network", retry: "internet", notes: [] }, "network"),
    ).toBe(true);
    expect(modeShowsError({ kind: "off", notes: [] }, "device_lost")).toBe(false);
  });
  it("waits for the app of a running call, and keeps a way to stop alone", () => {
    const on = laneInput((i) => {
      i.translationEnabled = true;
      i.outbound = { ...i.outbound, state: { name: "streaming", blockCause: null }, output: "translation" };
    });
    expect(modeView(CALL_BOTH, on)).toEqual({
      kind: "live",
      connection: "ok",
      retry: null,
      notes: ["listenWaitsForApp"],
    });
    expect(modeView(LISTEN_ONLY, on)).toEqual({
      kind: "live",
      connection: "connecting",
      retry: null,
      notes: [],
    });
  });
});
