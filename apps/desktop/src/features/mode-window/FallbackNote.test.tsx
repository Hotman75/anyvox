import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Separation, VoiceOption } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { FallbackNote } from "./FallbackNote";

const SLOW: Separation = { available: true, state: "fellBack", fallback: "tooSlow" };
const note = (state: Separation, option: VoiceOption = "separateVoices") => (
  <FallbackNote option={option} state={state} />
);
const shown = () => screen.queryByRole("status")?.textContent ?? null;

describe("FallbackNote", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    useEngine.setState({ fallbackDismissed: { separateVoices: false, voicePerPerson: false } });
  });

  it("tells why the voices are no longer separated", () => {
    const view = render(note({ ...SLOW, state: "on", fallback: null }));
    expect(shown()).toBeNull();
    view.rerender(note(SLOW));
    expect(shown()).toContain("your computer can't keep up");
    view.rerender(note({ ...SLOW, fallback: "secondSessionRefused" }));
    expect(shown()).toContain("Google refused a second connection");
    view.rerender(note({ ...SLOW, fallback: "unavailable" }));
    expect(shown()).toContain("could not start");
  });

  it("tells why everyone has the same voice again", () => {
    render(note(SLOW, "voicePerPerson"));
    expect(shown()).toContain("Everyone has the same voice again");
  });

  it("stays closed, the settings looked at meanwhile, until it gives up anew", async () => {
    const view = render(note(SLOW));
    await userEvent.click(screen.getByRole("button"));
    expect(shown()).toBeNull();
    view.unmount();
    render(note(SLOW));
    expect(shown()).toBeNull();
    act(() =>
      useEngine.setState({ fallbackDismissed: { separateVoices: false, voicePerPerson: false } }),
    );
    expect(shown()).toContain("can't keep up");
  });
});
