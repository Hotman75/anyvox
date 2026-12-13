import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { App } from "../../ipc/types";
import { AppLine } from "./AppLine";
import { appLineState } from "./appState";

const MEET: App = { id: "meet", displayName: "Meet app", isBrowser: false };

describe("appLineState", () => {
  it("tells none, playing, muted and absent", () => {
    expect(appLineState(null, [MEET])).toBe("none");
    expect(appLineState("meet", [MEET])).toBe("playing");
    expect(appLineState("meet", [])).toBe("muted");
    expect(appLineState("meet", [], true)).toBe("absent");
    expect(appLineState("meet", [MEET], true)).toBe("playing");
  });
});

describe("AppLine", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("shows the name and the state, and changes on click", async () => {
    const onChange = vi.fn();
    render(<AppLine label="Call app" state="playing" app={MEET} onChange={onChange} />);
    expect(screen.getByText("Meet app")).toBeTruthy();
    expect(screen.getByText("Playing sound")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Change: Call app" }));
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["none", "None chosen"],
    ["muted", "Silent for now"],
    ["absent", "Not found: is it still running?"],
  ] as const)("tells the %s state", (state, text) => {
    render(<AppLine label="Call app" state={state} onChange={() => {}} />);
    expect(screen.getByText(text)).toBeTruthy();
  });

  it("is greyed out with its reason", async () => {
    const onChange = vi.fn();
    render(
      <AppLine
        label="Call app"
        state="none"
        disabled
        disabledReason="Windows 11 needed"
        onChange={onChange}
      />,
    );
    const button = screen.getByRole("button") as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(button.getAttribute("aria-describedby")).toBe(screen.getByText("Windows 11 needed").id);
    await userEvent.click(button);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("is frozen while translating, with the lock note", () => {
    render(<AppLine label="Call app" state="playing" app={MEET} locked onChange={() => {}} />);
    const button = screen.getByRole("button") as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(button.getAttribute("aria-describedby")).toBe(screen.getByText("Stop to change").id);
  });
});
