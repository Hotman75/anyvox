import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { SettingsWindow } from "./SettingsWindow";

let section = "general";

describe("SettingsWindow", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    // The window is asked for the section it opened on.
    invokeMock.mockImplementation((command, args) =>
      Promise.resolve(command === "settings_section" ? section : args),
    );
    useEngine.setState({ snapshot: snapshot(), lastError: null });
  });
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("leaves try my voice when its section is left, even before it is confirmed", async () => {
    section = "tryVoice";
    render(<SettingsWindow initial="tryVoice" />);
    await userEvent.click(screen.getByRole("button", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
    // The engine has not confirmed the switch yet: leaving still stops it
    // (Rust knows this window asked for it, and switches back to the call).
    await userEvent.click(screen.getByRole("button", { name: "Audio" }));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
    expect(calls("leave_try_voice")).toEqual([undefined]);
  });

  it("never switches the mode when try my voice is only visited during a translation", async () => {
    // Listening to an application, then the settings opened and browsed:
    // the section left must not take the engine back to the call mode,
    // which would stop the translation.
    section = "general";
    useEngine.setState({
      snapshot: snapshot((s) => {
        s.mode = "listen";
        s.translationEnabled = true;
      }),
    });
    render(<SettingsWindow initial="general" />);
    await userEvent.click(screen.getByRole("button", { name: "Try my voice" }));
    await userEvent.click(screen.getByRole("button", { name: "Audio" }));
    await userEvent.click(screen.getByRole("button", { name: "Usage" }));
    act(() => {});
    expect(calls("set_mode")).toEqual([]);
    expect(calls("set_translation_enabled")).toEqual([]);
  });

  it("takes the shortcut back when it loads, whatever its section", async () => {
    section = "usage";
    render(<SettingsWindow initial="usage" />);
    await waitFor(() => expect(calls("suspend_toggle_shortcut")).toEqual([{ suspended: false }]));
  });

  it("does not touch the mode when moving between other sections", async () => {
    section = "general";
    render(<SettingsWindow initial="general" />);
    await userEvent.click(screen.getByRole("button", { name: "Audio" }));
    await userEvent.click(screen.getByRole("button", { name: "Usage" }));
    act(() => {});
    expect(calls("set_mode")).toEqual([]);
  });

  it("opens each section at its top, whatever the scroll of the one left", async () => {
    section = "general";
    render(<SettingsWindow initial="general" />);
    const content = document.querySelector("main.contenu") as HTMLElement;
    content.scrollTop = 240;
    await userEvent.click(screen.getByRole("button", { name: "Audio" }));
    expect(content.scrollTop).toBe(0);
    content.scrollTop = 120;
    await userEvent.click(screen.getByRole("button", { name: "Usage" }));
    expect(content.scrollTop).toBe(0);
  });

  it("asks what closing the window does, and saves the choice", async () => {
    section = "general";
    render(<SettingsWindow initial="general" />);
    const group = screen.getByRole("radiogroup", { name: "When I close the window" });
    expect(screen.getByRole("radio", { name: "Minimize to the notification area" })).toBeTruthy();
    await userEvent.click(screen.getByRole("radio", { name: "Quit Anyvox" }));
    expect(group).toBeTruthy();
    expect(calls("set_close_action")).toEqual([{ action: "quit" }]);
  });

  it("saves the mode chosen for the next start", async () => {
    section = "general";
    render(<SettingsWindow initial="general" />);
    expect(screen.getByRole("radio", { name: "Call" }).getAttribute("aria-checked")).toBe("true");
    await userEvent.click(screen.getByRole("radio", { name: "Listen" }));
    expect(calls("set_start_mode")).toEqual([{ mode: "listen" }]);
    expect(calls("set_mode")).toEqual([]);
  });

  it("shows the first use again in the main window", async () => {
    section = "general";
    render(<SettingsWindow initial="general" />);
    await userEvent.click(screen.getByRole("button", { name: "Show first use again" }));
    expect(calls("set_onboarding_done")).toEqual([{ done: false }]);
    await waitFor(() => expect(calls("show_main_window")).toEqual([undefined]));
  });

  it("does not show the first use again during a translation or a voice try", async () => {
    section = "general";
    useEngine.setState({ snapshot: snapshot((s) => (s.translationEnabled = true)) });
    render(<SettingsWindow initial="general" />);
    const replay = screen.getByRole("button", { name: "Show first use again" });
    expect((replay as HTMLButtonElement).disabled).toBe(true);
    const hint = document.getElementById(replay.getAttribute("aria-describedby") ?? "");
    expect(hint?.textContent).toBe("Stop translating or trying your voice first");

    act(() => useEngine.setState({ snapshot: snapshot((s) => (s.mode = "tryVoice")) }));
    expect((replay as HTMLButtonElement).disabled).toBe(true);

    act(() => useEngine.setState({ snapshot: snapshot() }));
    expect((replay as HTMLButtonElement).disabled).toBe(false);
    expect(hint?.textContent).toBe(
      "Go through the first steps again: languages, connection, trying your voice",
    );
  });
});
