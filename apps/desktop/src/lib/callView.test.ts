import { describe, expect, it } from "vitest";
import { snapshot } from "../test/snapshot";
import { callView, viewShowsError } from "./callView";

describe("callView", () => {
  it("is off and ready with a key and two languages", () => {
    expect(callView(snapshot())).toEqual({ kind: "off" });
  });

  it("asks for languages before anything else but the key", () => {
    expect(callView(snapshot((s) => (s.settings.languages = null)))).toEqual({
      kind: "needsLanguages",
    });
    expect(
      callView(
        snapshot((s) => {
          s.settings.languages = null;
          s.apiKeyPresent = false;
        }),
      ),
    ).toEqual({ kind: "impossible", cause: "noKey", on: false });
  });

  it("maps each block cause", () => {
    const blocked = (cause: "keyMissing" | "keyRejected" | "quota" | "budget" | "configuration") =>
      callView(
        snapshot((s) => {
          s.translationEnabled = true;
          s.outbound.state = { name: "blocked", blockCause: cause };
        }),
      );
    expect(blocked("keyMissing")).toEqual({ kind: "impossible", cause: "noKey", on: true });
    expect(blocked("keyRejected")).toMatchObject({ cause: "key" });
    expect(blocked("quota")).toMatchObject({ cause: "quota" });
    expect(blocked("budget")).toMatchObject({ cause: "budget" });
    expect(blocked("configuration")).toMatchObject({ cause: "settings" });
  });

  it("stays generic when the block has no cause", () => {
    const view = callView(
      snapshot((s) => {
        s.translationEnabled = true;
        s.outbound.state = { name: "blocked", blockCause: null };
      }),
    );
    expect(view).toEqual({ kind: "impossible", cause: "settings", on: true });
  });

  it("is never live when the outbound direction is switched off", () => {
    const view = callView(
      snapshot((s) => {
        s.translationEnabled = true;
        s.settings.outboundEnabled = false;
        s.outbound.state = { name: "off", blockCause: null };
      }),
    );
    expect(view).toEqual({ kind: "outboundOff" });
  });

  it("knows which errors the view already tells", () => {
    expect(viewShowsError({ kind: "impossible", cause: "key", on: true }, "api_key_rejected")).toBe(
      true,
    );
    expect(viewShowsError({ kind: "live", connection: "weak", retry: "internet" }, "network")).toBe(
      true,
    );
    expect(viewShowsError({ kind: "off" }, "device_lost")).toBe(false);
  });

  it("shows a weak connection once the original voice is played", () => {
    const view = (output: "silence" | "original", lastError: string | null) =>
      callView(
        snapshot((s) => {
          s.translationEnabled = true;
          s.outbound.state = { name: "backoff", blockCause: null };
          s.outbound.output = output;
          s.outbound.lastError = lastError;
        }),
      );
    expect(view("silence", null)).toEqual({ kind: "live", connection: "connecting", retry: null });
    expect(view("original", "network")).toEqual({
      kind: "live",
      connection: "weak",
      retry: "internet",
    });
    expect(view("original", "protocol")).toMatchObject({ retry: "google" });
  });

  it("is live while streaming", () => {
    const s = snapshot((s) => {
      s.translationEnabled = true;
      s.outbound.state = { name: "streaming", blockCause: null };
      s.outbound.output = "translation";
    });
    expect(callView(s)).toEqual({ kind: "live", connection: "ok", retry: null });
  });
});
