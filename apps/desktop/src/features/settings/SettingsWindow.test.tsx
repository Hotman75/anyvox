import { act, render, screen } from "@testing-library/react";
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
    // The engine has not confirmed the switch yet: leaving still stops it.
    await userEvent.click(screen.getByRole("button", { name: "Audio" }));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }, { mode: "call" }]);
  });

  it("does not touch the mode when moving between other sections", async () => {
    section = "general";
    render(<SettingsWindow initial="general" />);
    await userEvent.click(screen.getByRole("button", { name: "Audio" }));
    await userEvent.click(screen.getByRole("button", { name: "Usage" }));
    act(() => {});
    expect(calls("set_mode")).toEqual([]);
  });
});
