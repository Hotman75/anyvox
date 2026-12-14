import { describe, expect, it } from "vitest";
import { CALL_BOTH, CALL_MINE, CALL_OTHER, LISTEN_ONLY } from "../test/assembly";
import { snapshot } from "../test/snapshot";
import type { App } from "../ipc/types";
import { canStartWithoutApp, launchAppRole, launchChoices, savedApp } from "./launchApp";

describe("launchAppRole", () => {
  it("asks for the call app when a call translates the other person", () => {
    expect(launchAppRole(snapshot((s) => (s.assembly = CALL_BOTH)))).toBe("call");
    expect(launchAppRole(snapshot((s) => (s.assembly = CALL_OTHER)))).toBe("call");
    expect(launchAppRole(snapshot((s) => (s.assembly = CALL_MINE)))).toBeNull();
  });

  it("asks for the listened app in listen mode", () => {
    const s = snapshot((s) => {
      s.mode = "listen";
      s.assembly = LISTEN_ONLY;
    });
    expect(launchAppRole(s)).toBe("listen");
  });

  it("never asks when Windows cannot capture one application, nor in speak", () => {
    expect(launchAppRole(snapshot((s) => (s.devices.appCaptureSupported = false)))).toBeNull();
    expect(
      launchAppRole(
        snapshot((s) => {
          s.mode = "speak";
          s.assembly = CALL_MINE;
        }),
      ),
    ).toBeNull();
  });

  it("reads the saved application of the role", () => {
    const s = snapshot((s) => {
      s.settings.callApp = "meet";
      s.settings.listenApp = "player";
    });
    expect(savedApp(s, "call")).toBe("meet");
    expect(savedApp(s, "listen")).toBe("player");
  });
});

const CHAT: App = { id: "c:\\apps\\chat\\chat.exe", displayName: "Chat", isBrowser: false };
const WEB: App = { id: "web", displayName: "Web browser", isBrowser: true };

describe("launchChoices", () => {
  it("offers the apps playing sound, the saved one among them", () => {
    expect(launchChoices([WEB, CHAT], CHAT.id)).toEqual([
      { ...WEB, silent: false },
      { ...CHAT, silent: false },
    ]);
    expect(launchChoices([WEB], null)).toEqual([{ ...WEB, silent: false }]);
  });

  it("offers the saved app first while it plays no sound", () => {
    expect(launchChoices([WEB], CHAT.id)).toEqual([
      { id: CHAT.id, displayName: "chat", isBrowser: false, silent: true },
      { ...WEB, silent: false },
    ]);
    expect(launchChoices([], "player")).toEqual([
      { id: "player", displayName: "player", isBrowser: false, silent: true },
    ]);
  });
});

describe("canStartWithoutApp", () => {
  it("lets a call translating both voices start with mine alone", () => {
    expect(canStartWithoutApp(snapshot((s) => (s.settings.callScope = "both")), "call")).toBe(true);
    expect(canStartWithoutApp(snapshot((s) => (s.settings.callScope = "other")), "call")).toBe(false);
    expect(canStartWithoutApp(snapshot((s) => (s.settings.callScope = "both")), "listen")).toBe(false);
  });
});
