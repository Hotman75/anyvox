import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Device, TryVoice } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { TryVoiceSection } from "./TryVoiceSection";

const trying = (tryVoice: TryVoice) =>
  snapshot((s) => {
    s.mode = "tryVoice";
    s.sentence = tryVoice;
  });
const phase = (p: TryVoice["phase"], tooLong = false): TryVoice => ({
  phase: p,
  outcome: "none",
  tooLong,
  maxSentenceSecs: 30,
});

describe("Try my voice", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("adds a star to the saved favorites, never over an empty list", async () => {
    // jsdom does not scroll: the menu keeps its active line in view.
    Element.prototype.scrollIntoView = () => {};
    render(
      <TryVoiceSection snapshot={snapshot((s) => void (s.settings.favoriteLanguages = ["ja"]))} />,
    );
    await userEvent.click(screen.getByRole("button", { name: /My language/ }));
    expect(screen.getByRole("group", { name: "Favorites" })).toBeTruthy();
    const german = screen.getAllByRole("option", { name: /German/ })[0]!;
    await userEvent.click(german.querySelector<HTMLButtonElement>("button.star")!);
    expect(calls("set_favorite_languages")).toEqual([{ codes: ["ja", "de"] }]);
  });

  it("starts the mode from the speak button", async () => {
    render(<TryVoiceSection snapshot={snapshot()} />);
    expect(screen.getByText("Press the microphone and speak")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
  });

  it("shows each phase of the sentence", () => {
    const { rerender } = render(
      <TryVoiceSection snapshot={trying(phase("listening"))} />,
    );
    const status = () => screen.getAllByRole("status")[0]?.textContent;
    expect(status()).toBe("I'm listening…");
    rerender(<TryVoiceSection snapshot={trying(phase("translating"))} />);
    expect(status()).toBe("Translating…");
    rerender(<TryVoiceSection snapshot={trying(phase("playing"))} />);
    expect(status()).toBe("Here is your sentence in English");
  });

  it("says when a sentence was cut for being too long", () => {
    render(<TryVoiceSection snapshot={trying(phase("playing", true))} />);
    expect(
      screen.getByText("Your sentence was too long: only its first 30 seconds are played."),
    ).toBeTruthy();
  });

  it("Stop ends the recording, and unmounting alone changes nothing", async () => {
    const { unmount } = render(<TryVoiceSection snapshot={trying(phase("listening"))} />);
    expect(screen.getByText(/click Stop to hear/, { selector: ".essai-s" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(calls("finish_try_voice")).toEqual([undefined]);
    unmount();
    expect(calls("set_mode")).toEqual([]);
  });

  it("gives the try up while it translates or plays", async () => {
    const { rerender } = render(<TryVoiceSection snapshot={trying(phase("translating"))} />);
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    rerender(<TryVoiceSection snapshot={trying(phase("playing"))} />);
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(calls("set_mode")).toEqual([{ mode: "call" }, { mode: "call" }]);
    expect(calls("finish_try_voice")).toEqual([]);
  });

  it("a double click on Stop does not cancel the try", async () => {
    const { rerender } = render(<TryVoiceSection snapshot={trying(phase("listening"))} />);
    fireEvent.click(screen.getByRole("button", { name: "Stop" }), { detail: 1 });
    rerender(<TryVoiceSection snapshot={trying(phase("translating"))} />);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }), { detail: 2 });
    expect(calls("finish_try_voice")).toEqual([undefined]);
    expect(calls("set_mode")).toEqual([]);
  });

  it("says that Windows plays to the virtual cable by default", () => {
    const cable: Device = {
      id: "cable",
      name: "CABLE Input",
      flow: "render",
      kind: "virtual",
      isDefault: true,
    };
    render(<TryVoiceSection snapshot={snapshot((s) => void (s.devices.render = [cable]))} />);
    expect(screen.getByText(/Windows uses the virtual cable by default/)).toBeTruthy();
  });

  it("says why nothing was played", () => {
    const ended = (outcome: TryVoice["outcome"]) =>
      snapshot((s) => void (s.sentence.outcome = outcome));
    const { rerender } = render(<TryVoiceSection snapshot={ended("noSpeech")} />);
    const notice = () => screen.getAllByRole("status")[1]?.textContent;
    expect(notice()).toContain("I didn't hear anything");
    rerender(<TryVoiceSection snapshot={ended("noTranslation")} />);
    expect(notice()).toContain("No translation came");
    rerender(<TryVoiceSection snapshot={ended("played")} />);
    expect(notice()).toBe("");
  });

  it("moves the focus to the button that replaces the one pressed", async () => {
    const { rerender } = render(<TryVoiceSection snapshot={snapshot()} />);
    await userEvent.click(screen.getByRole("button", { name: "Speak" }));
    rerender(<TryVoiceSection snapshot={trying(phase("listening"))} />);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Stop" }));
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    rerender(<TryVoiceSection snapshot={snapshot()} />);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Speak" }));
  });

  it("keeps its status regions mounted, changing only their text", () => {
    const { rerender } = render(<TryVoiceSection snapshot={snapshot()} />);
    const [status, notice] = screen.getAllByRole("status");
    expect(status?.textContent).toBe("Press the microphone and speak");
    expect(notice?.textContent).toBe("");
    rerender(<TryVoiceSection snapshot={trying(phase("listening"))} />);
    rerender(<TryVoiceSection snapshot={trying(phase("playing", true))} />);
    act(() => {});
    const [after, noticeAfter] = screen.getAllByRole("status");
    expect(after).toBe(status);
    expect(noticeAfter).toBe(notice);
    expect(after?.textContent).toBe("Here is your sentence in English");
    expect(noticeAfter?.textContent).toContain("first 30 seconds");
  });

  it("cannot start without a key, and says why", () => {
    render(<TryVoiceSection snapshot={snapshot((s) => (s.apiKeyPresent = false))} />);
    const speak = screen.getByRole("button", { name: "Speak" }) as HTMLButtonElement;
    expect(speak.disabled).toBe(true);
    const reason = document.getElementById(speak.getAttribute("aria-describedby") ?? "");
    expect(reason?.textContent).toBe("Add your Gemini key first, in the Gemini key section.");
  });

  it("shows a blocked session and its cause", () => {
    render(
      <TryVoiceSection
        snapshot={snapshot((s) => {
          s.mode = "tryVoice";
          s.sentence = phase("listening");
          s.outbound.state = { name: "blocked", blockCause: "quota" };
        })}
      />,
    );
    expect(screen.getAllByRole("status")[0]?.textContent).toBe("Your usage limit is reached");
    expect(screen.getByRole("button", { name: "Stop" })).toBeTruthy();
  });

  it("speaks French, informally", async () => {
    await i18n.changeLanguage("fr");
    render(<TryVoiceSection snapshot={trying(phase("playing", true))} />);
    expect(screen.getByText("Voici ta phrase en anglais")).toBeTruthy();
    expect(screen.getByText(/Ta phrase était trop longue/)).toBeTruthy();
  });

  it("waits for languages before speaking", () => {
    render(<TryVoiceSection snapshot={snapshot((s) => (s.settings.languages = null))} />);
    const speak = screen.getByRole("button", { name: "Speak" }) as HTMLButtonElement;
    expect(speak.disabled).toBe(true);
    expect(screen.getByText("Choose your language and the one to translate into first.")).toBeTruthy();
  });
});
