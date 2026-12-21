import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../../i18n";
import type { Snapshot } from "../../../ipc/types";
import { useEngine } from "../../../state/engine";
import { snapshot } from "../../../test/snapshot";
import { calls } from "../../../test/tauri";
import { BubbleWindow } from "../BubbleWindow";

const show = (change: (s: Snapshot) => void = () => {}) =>
  act(() =>
    useEngine.setState({
      snapshot: snapshot((s) => {
        s.settings.bubbleStyle = "compact";
        s.mode = "call";
        s.settings.callScope = "other";
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.devices.appCaptureSupported = true;
        s.assembly.voice = null;
        s.assembly.listen!.app = "call.exe";
        change(s);
      }),
      lastError: null,
    }),
  );

const live = (s: Snapshot) => {
  s.translationEnabled = true;
  s.translationElapsedMs = 754_000;
  s.inbound.state = { name: "streaming", blockCause: null };
  s.inbound.output = "translation";
};

/** The state, which holds the hover. */
const state = () => document.querySelector<HTMLElement>(".ce")!;

/** What the two languages read, in order. */
const pair = () =>
  within(screen.getByRole("toolbar"))
    .getAllByRole("button")
    .filter((b) => b.classList.contains("lb"))
    .map((b) => b.textContent);

describe("CompactBubble", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    // Not in jsdom; the language menu scrolls to its active option.
    Element.prototype.scrollIntoView = () => {};
    render(<BubbleWindow />);
  });
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("keeps start, stop and the way back to the main window", async () => {
    show();
    expect(screen.getByRole("toolbar").classList.contains("compacte")).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
    await userEvent.click(screen.getByRole("button", { name: "Back to the main window" }));
    expect(calls("show_main_window")).toEqual([undefined]);
    show(live);
    await userEvent.click(screen.getByRole("button", { name: "Stop translating" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: true }, { enabled: false }]);
  });

  it("goes to the next mode, only while not translating", async () => {
    show();
    const mode = () => screen.getByRole("button", { name: "Mode: Call" });
    await userEvent.click(mode());
    expect(calls("set_mode")).toEqual([{ mode: "listen" }]);
    show(live);
    expect(mode().getAttribute("aria-disabled")).toBe("true");
    expect(mode().title).toContain("Stop the translation to change mode");
    await userEvent.click(mode());
    expect(calls("set_mode")).toHaveLength(1);
  });

  it("changes who is translated with the arrow of a call, even while translating", async () => {
    show(live);
    expect(pair()).toEqual(["EN", "FR"]);
    await userEvent.click(screen.getByRole("button", { name: /The other$/ }));
    expect(calls("set_call_scope")).toEqual([{ scope: "mine" }]);
    show((s) => void (s.settings.callScope = "mine"));
    expect(pair()).toEqual(["FR", "EN"]);
    show((s) => void (s.settings.callScope = "both"));
    expect(pair()).toEqual(["FR", "EN"]);
    expect(screen.getByRole("button", { name: /Both$/ })).toBeTruthy();
  });

  it("only shows the way when the mode has one", () => {
    show((s) => void (s.mode = "listen"));
    expect(pair()).toEqual(["EN", "FR"]);
    expect(document.querySelector("button.cf")).toBeNull();
    show((s) => void (s.mode = "speak"));
    expect(pair()).toEqual(["FR", "EN"]);
  });

  it("cannot choose the other side where Windows cannot capture it", async () => {
    show((s) => {
      s.devices.appCaptureSupported = false;
      s.settings.callScope = "mine";
    });
    const arrow = document.querySelector<HTMLButtonElement>("button.cf")!;
    expect(arrow.getAttribute("aria-disabled")).toBe("true");
    await userEvent.click(arrow);
    expect(calls("set_call_scope")).toEqual([]);
  });

  it("opens the language menu from a language", async () => {
    show();
    await userEvent.click(screen.getByRole("button", { name: /^Change my language/ }));
    expect(screen.getByRole("listbox")).toBeTruthy();
  });

  it("marks a language not chosen yet", () => {
    show((s) => void (s.settings.languages = null));
    expect(pair()).toEqual(["?", "?"]);
  });

  it("gives time and cost on hover, still until the pointer comes back", () => {
    show(live);
    fireEvent.pointerEnter(state());
    const first = state().title;
    expect(first).toContain("Translating · 12:34 · Cost: ");
    show((s) => {
      live(s);
      s.translationElapsedMs = 755_000;
    });
    expect(state().title).toBe(first);
    expect(screen.getByRole("timer").textContent).toBe("12:35");
    fireEvent.pointerEnter(state());
    expect(state().title).toContain("12:35");
  });

  it("says in the hover why it cannot start, and opens the main window", async () => {
    show((s) => void (s.apiKeyPresent = false));
    expect(screen.getByRole("alert").textContent).toContain("No key saved.");
    expect(state().title).toContain("No key saved.");
    await userEvent.click(screen.getByRole("button", { name: "Open the main window to see why" }));
    expect(calls("show_main_window")).toEqual([undefined]);
  });

  it("signals with the same words what the full bubble tells, time and cost after", () => {
    show((s) => {
      live(s);
      s.inbound.appMissing = true;
    });
    expect(screen.getByRole("status").textContent).toContain("App not playing · ");
    expect(state().classList.contains("attention")).toBe(true);
    fireEvent.pointerEnter(state());
    expect(state().title).toMatch(/^App not playing · [^]*\nTranslating · 12:34 · Cost: /);
  });

  it("says why it stopped by itself", () => {
    show();
    expect(screen.getByRole("status").textContent).toBe("Ready");
    act(() => useEngine.setState({ lastError: "idle_stopped" }));
    expect(state().title).toContain("Press to resume translating");
  });

  it("pauses and resumes while translating, and tells the pause", async () => {
    show();
    expect(screen.queryByRole("button", { name: "Pause translation" })).toBeNull();
    show(live);
    await userEvent.click(screen.getByRole("button", { name: "Pause translation" }));
    expect(calls("set_translation_paused")).toEqual([{ paused: true }]);
    show((s) => {
      live(s);
      s.translationPaused = true;
    });
    expect(screen.getByRole("status").textContent).toContain("Paused");
    await userEvent.click(screen.getByRole("button", { name: "Resume translation" }));
    expect(calls("set_translation_paused")).toEqual([{ paused: true }, { paused: false }]);
    expect(screen.getByRole("button", { name: "Stop translating" })).toBeTruthy();
  });
});
