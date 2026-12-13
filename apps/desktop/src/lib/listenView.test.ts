import { describe, expect, it } from "vitest";
import { snapshot } from "../test/snapshot";
import { listenView } from "./listenView";

const chosen = snapshot((s) => (s.settings.listenApp = "player"));

describe("listenView", () => {
  it("needs an application, then is ready", () => {
    expect(listenView(snapshot())).toEqual({ kind: "needsApp" });
    expect(listenView(chosen)).toEqual({ kind: "off" });
  });

  it("asks for the key, then the languages, before the application", () => {
    expect(listenView(snapshot((s) => (s.apiKeyPresent = false)))).toEqual({
      kind: "impossible",
      cause: "noKey",
      on: false,
    });
    expect(listenView(snapshot((s) => (s.settings.languages = null)))).toEqual({
      kind: "needsLanguages",
    });
  });

  it("tells when Windows cannot capture one application", () => {
    expect(listenView(snapshot((s) => (s.devices.appCaptureSupported = false)))).toEqual({
      kind: "unsupported",
    });
  });

  it("follows the inbound direction once on", () => {
    const on = (change: (s: ReturnType<typeof snapshot>) => void) =>
      listenView(
        snapshot((s) => {
          s.settings.listenApp = "player";
          s.translationEnabled = true;
          change(s);
        }),
      );
    expect(on(() => {})).toEqual({ kind: "live", connection: "connecting" });
    expect(on((s) => (s.inbound.state = { name: "streaming", blockCause: null }))).toEqual({
      kind: "live",
      connection: "ok",
    });
    expect(on((s) => (s.inbound.state = { name: "blocked", blockCause: "quota" }))).toEqual({
      kind: "impossible",
      cause: "quota",
      on: true,
    });
    expect(
      on((s) => (s.inbound.connection = { quality: "unavailable", cause: "no_internet" })),
    ).toEqual({ kind: "impossible", cause: "internet", on: true });
  });
});
