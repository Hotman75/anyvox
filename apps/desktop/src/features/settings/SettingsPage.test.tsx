import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock, listenMock } from "../../test/tauri";
import type { SettingsPage as Page } from "../../ipc/window";
import { useSettingsPage } from "../../state/settingsPage";
import { MainWindow } from "../../MainWindow";

/** The main window, its settings open on `page`. */
const show = (page: Page) => {
  useSettingsPage.getState().open(page);
  render(<MainWindow />);
};
/** Back to the list, then another section. */
const goTo = async (name: string) => {
  await userEvent.click(screen.getByRole("button", { name: "Back" }));
  await userEvent.click(line(name));
};
const line = (name: string) =>
  within(screen.getByRole("navigation", { name: "Settings sections" })).getByRole("button", {
    name: new RegExp(`^${name}`),
  });
const media = window.matchMedia;

describe("SettingsPage", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    useEngine.setState({ snapshot: snapshot(), lastError: null });
  });
  afterEach(() => {
    act(() => {
      useSettingsPage.setState({ page: null });
      useEngine.setState({ snapshot: null, lastError: null });
    });
    window.matchMedia = media;
  });

  it("leaves try my voice when its section is left, even before it is confirmed", async () => {
    show("tryVoice");
    await userEvent.click(screen.getByRole("button", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
    // The engine has not confirmed the switch yet: leaving still stops it
    // (Rust knows this window asked for it, and switches back to the call).
    await goTo("Audio");
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
    expect(calls("leave_try_voice")).toEqual([undefined]);
  });

  it("never switches the mode when try my voice is only visited during a translation", async () => {
    // Listening to an application, then the settings opened and browsed:
    // the section left must not take the engine back to the call mode,
    // which would stop the translation.
    useEngine.setState({
      snapshot: snapshot((s) => {
        s.mode = "listen";
        s.translationEnabled = true;
      }),
    });
    show("general");
    await goTo("Try my voice");
    await goTo("Audio");
    await goTo("Usage");
    act(() => {});
    expect(calls("set_mode")).toEqual([]);
    expect(calls("set_translation_enabled")).toEqual([]);
  });

  it("does not touch the mode when moving between other sections", async () => {
    show("general");
    await goTo("Audio");
    await goTo("Usage");
    act(() => {});
    expect(calls("set_mode")).toEqual([]);
  });

  it("opens each section at its top, whatever the scroll of the one left", async () => {
    show("general");
    const content = document.querySelector("main.contenu") as HTMLElement;
    content.scrollTop = 240;
    await goTo("Audio");
    expect(content.scrollTop).toBe(0);
    content.scrollTop = 120;
    await goTo("Usage");
    expect(content.scrollTop).toBe(0);
  });

  it("asks what closing the window does, and saves the choice", async () => {
    show("general");
    const group = screen.getByRole("radiogroup", { name: "When I close the window" });
    expect(screen.getByRole("radio", { name: "Minimize to the notification area" })).toBeTruthy();
    await userEvent.click(screen.getByRole("radio", { name: "Quit Anyvox" }));
    expect(group).toBeTruthy();
    expect(calls("set_close_action")).toEqual([{ action: "quit" }]);
  });

  it("saves the mode chosen for the next start", async () => {
    show("general");
    expect(screen.getByRole("radio", { name: "Call" }).getAttribute("aria-checked")).toBe("true");
    await userEvent.click(screen.getByRole("radio", { name: "Listen" }));
    expect(calls("set_start_mode")).toEqual([{ mode: "listen" }]);
    expect(calls("set_mode")).toEqual([]);
  });

  it("shows the first use again in the main window", async () => {
    show("general");
    await userEvent.click(screen.getByRole("button", { name: "Show first use again" }));
    expect(calls("set_onboarding_done")).toEqual([{ done: false }]);
    // The settings make room for it.
    await waitFor(() => expect(useSettingsPage.getState().page).toBeNull());
  });

  it("does not show the first use again during a translation or a voice try", async () => {
    useEngine.setState({ snapshot: snapshot((s) => (s.translationEnabled = true)) });
    show("general");
    const replay = screen.getByRole("button", { name: "Show first use again" });
    expect((replay as HTMLButtonElement).disabled).toBe(true);
    const hint = document.getElementById(replay.getAttribute("aria-describedby") ?? "");
    expect(hint?.textContent).toBe("Stop translating or trying your voice first");

    act(() => useEngine.setState({ snapshot: snapshot((s) => (s.mode = "tryVoice")) }));
    expect((replay as HTMLButtonElement).disabled).toBe(true);

    act(() => useEngine.setState({ snapshot: snapshot() }));
    expect((replay as HTMLButtonElement).disabled).toBe(false);
    expect(hint?.textContent).toBe(
      "Go through the first steps again: languages, connection, trying your voice, several people",
    );
  });

  it("goes back one step at a time, with the arrow or Escape, to the main window", async () => {
    render(<MainWindow />);
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(document.activeElement).toBe(line("General"));
    await userEvent.click(line("Audio"));
    expect(screen.getByRole("heading", { level: 1, name: "Audio" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    // The keyboard goes on from the section just left.
    expect(document.activeElement).toBe(line("Audio"));
    await userEvent.keyboard("{Enter}");
    await userEvent.keyboard("{Escape}");
    expect(line("Audio")).toBeTruthy();
    await userEvent.keyboard("{Escape}");
    expect(screen.getByRole("tab", { name: "Call" })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Settings" }));
  });

  it("shows the sections beside the one open in a wide window", async () => {
    window.matchMedia = vi.fn((query: string) => ({ ...media(query), matches: true }));
    show("menu");
    expect(screen.getByRole("heading", { level: 1, name: "General" })).toBeTruthy();
    expect(line("General").getAttribute("aria-current")).toBe("page");
    await userEvent.click(line("Usage"));
    expect(screen.getByRole("heading", { level: 1, name: "Usage" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("tab", { name: "Call" })).toBeTruthy();
  });

  it("tells that the translation goes on, and can stop it", async () => {
    show("audio");
    expect(screen.queryByText("Translation in progress")).toBeNull();
    act(() => useEngine.setState({ snapshot: snapshot((s) => (s.translationEnabled = true)) }));
    expect(screen.getByText("Translation in progress")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: false }]);
  });

  it("opens on the section the tray asks for", async () => {
    let tell = () => {};
    let asked: string | null = "usage";
    listenMock.mockImplementation((channel, handler) => {
      if (channel === "settings:section") tell = () => handler({ payload: null } as never);
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "take_settings_section" ? asked : undefined),
    );
    render(<MainWindow />);
    expect(await screen.findByRole("heading", { level: 1, name: "Usage" })).toBeTruthy();
    asked = "menu";
    await act(async () => tell());
    expect(line("General")).toBeTruthy();
  });
});
