import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { App, Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { ModeTabs } from "../mode-tabs/ModeTabs";
import { ListenWindow } from "./ListenWindow";

const show = (s: Snapshot, lastError: string | null = null) =>
  act(() => useEngine.setState({ snapshot: s, lastError }));

const PLAYER: App = { id: "player", displayName: "Video player", isBrowser: false };
const BROWSER: App = { id: "web", displayName: "Web browser", isBrowser: true };

const listening = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.mode = "listen";
    s.devices.apps = [BROWSER, PLAYER];
    change(s);
  });

describe("ListenWindow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("chooses the application among those playing sound", async () => {
    render(<ListenWindow />);
    show(listening());
    const radios = screen.getAllByRole("radio").map((r) => r.textContent);
    expect(radios).toEqual(["Web browser", "Video player"]);
    expect(screen.getByRole("button", { name: "Start listening" })).toHaveProperty(
      "disabled",
      true,
    );
    expect(screen.getByText("Choose an app first")).toBeTruthy();
    await userEvent.click(screen.getByRole("radio", { name: /Video player/ }));
    expect(calls("select_listen_app")).toEqual([{ id: "player" }]);
  });

  it("starts and stops listening, the chosen application fixed while on", async () => {
    render(<ListenWindow />);
    show(listening((s) => (s.settings.listenApp = "player")));
    expect(screen.getByRole("radio", { name: /Video player/ }).getAttribute("aria-checked")).toBe(
      "true",
    );
    await userEvent.click(screen.getByRole("button", { name: "Start listening" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]);

    show(
      listening((s) => {
        s.settings.listenApp = "player";
        s.translationEnabled = true;
        s.translationElapsedMs = 65_000;
        s.inbound.state = { name: "streaming", blockCause: null };
      }),
    );
    expect(screen.queryAllByRole("radio")).toHaveLength(0);
    expect(screen.getByText("App being translated")).toBeTruthy();
    expect(screen.getByRole("timer").textContent).toBe("1:05");
    expect(screen.getByRole("group", { name: "Translation activity" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Stop listening" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: true }, { enabled: false }]);
  });

  it("warns that a browser is turned down whole, before starting only", () => {
    render(<ListenWindow />);
    show(listening((s) => (s.settings.listenApp = "player")));
    expect(screen.queryByText("The whole browser will be turned down.")).toBeNull();
    show(listening((s) => (s.settings.listenApp = "web")));
    expect(screen.getByText("The whole browser will be turned down.")).toBeTruthy();
    show(
      listening((s) => {
        s.settings.listenApp = "web";
        s.translationEnabled = true;
        s.inbound.state = { name: "streaming", blockCause: null };
      }),
    );
    expect(screen.queryByText("The whole browser will be turned down.")).toBeNull();
  });

  it("keeps the chosen application listed while it is silent", () => {
    render(<ListenWindow />);
    show(
      listening((s) => {
        s.settings.listenApp = "gone";
        s.devices.apps = [];
      }),
    );
    const chosen = screen.getByRole("radio", { name: /Chosen app/ });
    expect(chosen.getAttribute("aria-checked")).toBe("true");
    expect(chosen.textContent).toContain("Silent for now");
  });

  it("shows the volume of the original, 5 % at least", () => {
    render(<ListenWindow />);
    show(listening((s) => (s.settings.originalVolume = 40)));
    const slider = screen.getByRole("slider", { name: "Original volume during the translation" });
    expect(slider.getAttribute("min")).toBe("5");
    expect((slider as HTMLInputElement).value).toBe("40");
  });

  it("tells when Windows cannot capture one application", () => {
    render(<ListenWindow />);
    show(listening((s) => (s.devices.appCaptureSupported = false)));
    expect(screen.getByText(/listen mode needs Windows 11/)).toBeTruthy();
    expect(screen.queryAllByRole("radio")).toHaveLength(0);
  });

  it("translates the volume error", () => {
    render(<ListenWindow />);
    show(listening(), "app_volume_unavailable");
    expect(screen.getByRole("alert").textContent).toContain("The app's volume cannot be changed");
  });
});

describe("ModeTabs", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("switches between Call and Listen, Record not there yet", async () => {
    render(<ModeTabs />);
    show(snapshot());
    expect(screen.getByRole("tab", { name: "Call" }).getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("tab", { name: /Record/ })).toHaveProperty("disabled", true);
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    expect(calls("set_mode")).toEqual([{ mode: "listen" }]);

    show(snapshot((s) => (s.mode = "listen")));
    expect(screen.getByRole("tab", { name: "Listen" }).getAttribute("aria-selected")).toBe("true");
    await userEvent.click(screen.getByRole("tab", { name: "Call" }));
    expect(calls("set_mode")).toEqual([{ mode: "listen" }, { mode: "call" }]);
  });
});
