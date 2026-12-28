import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Snapshot, TextLine } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { useText } from "../../state/text";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { SubtitlesWindow } from "./SubtitlesWindow";
import { CLEAR_AFTER_MS } from "./useRecentLines";

const line = (id: number, translated: string, mine = false): TextLine => ({
  id,
  direction: mine ? "outbound" : "inbound",
  translated,
  spoken: "",
});

const say = (...lines: TextLine[]) => act(() => useText.setState({ lines }));
const wait = (ms: number) => act(() => void vi.advanceTimersByTime(ms));

function open(edit?: (s: Snapshot) => void) {
  useEngine.setState({ snapshot: snapshot(edit) });
  return render(<SubtitlesWindow />);
}

describe("SubtitlesWindow", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    useText.setState({ lines: [] });
    useEngine.setState({ snapshot: null });
  });

  it("is see-through around the band, only while it shows", () => {
    const view = open();
    expect(document.documentElement.classList.contains("view-subtitles")).toBe(true);
    view.unmount();
    expect(document.documentElement.classList.contains("view-subtitles")).toBe(false);
  });

  it("shows the sentence being said and the one before it", () => {
    open();
    expect(screen.getByText(/Subtitles show here/)).toBeTruthy();
    say(line(1, "One."), line(2, "Two."), line(3, "Three"));
    expect(screen.queryByText(/Subtitles show here/)).toBeNull();
    expect(screen.queryByText("One.")).toBeNull();
    expect(screen.getByText("Two.").className).toBe("");
    expect(screen.getByText("Three").className).toBe("en-cours");
  });

  it("clears the text after a silence, and only then", () => {
    open();
    say(line(1, "Hello"));
    wait(CLEAR_AFTER_MS - 100);
    say(line(1, "Hello there"));
    wait(CLEAR_AFTER_MS - 100);
    expect(screen.getByText("Hello there")).toBeTruthy();
    wait(100);
    expect(screen.queryByText("Hello there")).toBeNull();
    expect(screen.getByRole("region", { name: "Anyvox subtitles" })).toBeTruthy();
    // What was cleared does not come back with the next sentence.
    say(line(1, "Hello there"), line(2, "Next"));
    expect(screen.queryByText("Hello there")).toBeNull();
    expect(screen.getByText("Next")).toBeTruthy();
  });

  it("brings a cleared line back when it goes on", () => {
    open();
    say(line(1, "Before"), line(2, "I think"));
    wait(CLEAR_AFTER_MS);
    say(line(1, "Before"), line(2, "I think so"));
    expect(screen.getByText("I think so")).toBeTruthy();
    expect(screen.queryByText("Before")).toBeNull();
    wait(CLEAR_AFTER_MS);
    expect(screen.queryByText("I think so")).toBeNull();
  });

  it("keeps both sides while either goes on", () => {
    open((s) => void (s.settings.subtitlesOwnWords = true));
    say(line(1, "They say"), line(2, "Yes", true));
    wait(CLEAR_AFTER_MS - 100);
    say(line(1, "They say more"), line(2, "Yes", true));
    wait(CLEAR_AFTER_MS - 100);
    expect(screen.getByText("They say more")).toBeTruthy();
    wait(100);
    expect(screen.queryByText("They say more")).toBeNull();
    // Goes on after the silence, though a later line was cleared with it.
    say(line(1, "They say more again"), line(2, "Yes", true));
    expect(screen.getByText("They say more again")).toBeTruthy();
    expect(screen.queryByText("Yes")).toBeNull();
  });

  it("shows a translation that comes after a later line was cleared", () => {
    open((s) => void (s.settings.subtitlesOwnWords = true));
    say(line(3, "", true), line(4, "Theirs"));
    wait(CLEAR_AFTER_MS);
    say(line(3, "Mine", true), line(4, "Theirs"));
    expect(screen.getByText("Mine")).toBeTruthy();
  });

  it("starts over with a new translation, whose lines count from the start", () => {
    open();
    say(line(7, "Old"));
    wait(CLEAR_AFTER_MS);
    say();
    say(line(1, "New"));
    expect(screen.getByText("New")).toBeTruthy();
  });

  it("leaves the user's own words out unless asked for", () => {
    open();
    say(line(1, "Theirs"), line(2, "Mine", true));
    expect(screen.queryByText("Mine")).toBeNull();
    act(() =>
      useEngine.setState({ snapshot: snapshot((s) => void (s.settings.subtitlesOwnWords = true)) }),
    );
    expect(screen.getByText("Mine")).toBeTruthy();
    expect(screen.getByRole("img", { name: "Me" })).toBeTruthy();
  });

  it("pins, unpins and closes", () => {
    open();
    const pin = screen.getByRole("button", { name: "Always on top" });
    expect(pin.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(pin);
    expect(calls("set_subtitles_pinned")).toEqual([{ pinned: false }]);
    act(() =>
      useEngine.setState({ snapshot: snapshot((s) => void (s.settings.subtitlesPinned = false)) }),
    );
    expect(pin.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(screen.getByRole("button", { name: "Close the subtitle band" }));
    expect(calls("set_subtitles_shown")).toEqual([{ shown: false }]);
  });
});
