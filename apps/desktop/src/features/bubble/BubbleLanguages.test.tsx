import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { stopMouseDownOnDragRegions } from "../../test/dragRegion";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { BubbleWindow } from "./BubbleWindow";

const show = (s: Snapshot) => act(() => useEngine.setState({ snapshot: s, lastError: null }));

// jsdom does not scroll.
Element.prototype.scrollIntoView = () => {};

const MINE = "Change my language (French)";
const THEIRS = "Change the other language (English)";

describe("BubbleWindow languages", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("shows the pair as buttons, outside the drag region", () => {
    render(<BubbleWindow />);
    show(snapshot());
    const group = screen.getByRole("group", { name: "Languages" });
    const mine = within(group).getByRole("button", { name: MINE });
    expect(mine.hasAttribute("data-tauri-drag-region")).toBe(false);
    expect(mine.getAttribute("aria-expanded")).toBe("false");
    expect(within(group).getByRole("button", { name: THEIRS })).toBeTruthy();
  });

  it("has no arrow in a call, which may go both ways, but keeps a gap to drag", () => {
    render(<BubbleWindow />);
    show(snapshot());
    const gap = screen.getByRole("group", { name: "Languages" }).querySelector(".lp-fl")!;
    expect(gap.querySelector("svg")).toBeNull();
    expect(gap.hasAttribute("data-tauri-drag-region")).toBe(true);
  });

  it("points the arrow to the other language when speaking", () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.mode = "speak")));
    const group = screen.getByRole("group", { name: "Translation: French to English" });
    expect(group.querySelector(".lp-fl svg")).toBeTruthy();
  });

  it("puts the language heard first when listening, as the main window", () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.mode = "listen")));
    const group = screen.getByRole("group", { name: "Translation: English to French" });
    expect(within(group).getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual([
      "Original audio: English",
      "Translate to: French",
    ]);
  });

  it("opens the menu under the bubble, focused, with recent languages", async () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.settings.recentLanguages = ["de"])));
    const mine = screen.getByRole("button", { name: MINE });
    await userEvent.click(mine);
    expect(mine.getAttribute("aria-expanded")).toBe("true");
    const search = screen.getByRole("combobox", { name: "Search for a language" });
    expect(document.activeElement).toBe(search);
    // Under the bubble, not in it: the window fits both.
    expect(screen.getByRole("toolbar").contains(search)).toBe(false);
    expect(screen.getByRole("listbox", { name: "My language" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "Recent" }).textContent).toContain("German");
  });

  it("saves a choice at once when not translating, and gives the focus back", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const theirs = screen.getByRole("button", { name: THEIRS });
    await userEvent.click(theirs);
    await userEvent.type(screen.getByRole("combobox"), "German{Enter}");
    expect(calls("set_languages")).toEqual([{ languages: { mine: "fr", theirs: "de" } }]);
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Change the other language (German)" }),
    );
  });

  it("closes on Escape and on a click outside, focus back on Escape", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const mine = screen.getByRole("button", { name: MINE });
    await userEvent.click(mine);
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(document.activeElement).toBe(mine);

    await userEvent.click(mine);
    expect(screen.getByRole("listbox")).toBeTruthy();
    await userEvent.click(screen.getByRole("group", { name: "Mode" }));
    expect(screen.queryByRole("listbox")).toBeNull();

    // The button itself toggles the menu.
    await userEvent.click(mine);
    await userEvent.click(mine);
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(calls("set_languages")).toEqual([]);
  });

  it("closes on a press on the bubble's drag area, the window back to its size", async () => {
    invokeMock.mockImplementation((command: string) =>
      Promise.resolve(command === "bubble_room" ? { above: 800, below: 0 } : undefined),
    );
    // As in the app: a press there starts moving the window, its mousedown
    // never reaches the page and the focus stays in the menu.
    const restore = stopMouseDownOnDragRegions();
    try {
      render(<BubbleWindow />);
      show(snapshot());
      const toolbar = screen.getByRole("toolbar");
      const stack = toolbar.parentElement!;
      await userEvent.click(screen.getByRole("button", { name: MINE }));
      await waitFor(() => expect(stack.classList.contains("haut")).toBe(true));
      await userEvent.click(toolbar);
      expect(screen.queryByRole("listbox")).toBeNull();
      // Closed as by Escape: the panel is gone, the bubble back down.
      expect(stack.querySelector(".bulle-panneau")).toBeNull();
      expect(stack.classList.contains("haut")).toBe(false);
      expect(calls("set_languages")).toEqual([]);
    } finally {
      restore();
    }
  });

  it("closes when the window loses the focus", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    await userEvent.click(screen.getByRole("button", { name: MINE }));
    act(() => void window.dispatchEvent(new Event("blur")));
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("asks before changing while translating", async () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.translationEnabled = true)));
    const theirs = screen.getByRole("button", { name: THEIRS });
    await userEvent.click(theirs);
    await userEvent.type(screen.getByRole("combobox"), "German{Enter}");
    // Shown at once, sent once confirmed.
    const ask = screen.getByRole("alertdialog");
    expect(ask.textContent).toContain("German");
    expect(calls("set_languages")).toEqual([]);
    expect(screen.getByRole("button", { name: "Change the other language (German)" })).toBeTruthy();

    await userEvent.click(within(ask).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(calls("set_languages")).toEqual([]);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: THEIRS }));

    await userEvent.click(screen.getByRole("button", { name: THEIRS }));
    await userEvent.type(screen.getByRole("combobox"), "German{Enter}");
    await userEvent.click(
      within(screen.getByRole("alertdialog")).getByRole("button", { name: "Confirm" }),
    );
    expect(calls("set_languages")).toEqual([{ languages: { mine: "fr", theirs: "de" } }]);
  });

  it("sends a waiting change as is once translation stops", async () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.translationEnabled = true)));
    await userEvent.click(screen.getByRole("button", { name: MINE }));
    await userEvent.type(screen.getByRole("combobox"), "German{Enter}");
    expect(screen.getByRole("alertdialog")).toBeTruthy();
    show(snapshot());
    await waitFor(() =>
      expect(calls("set_languages")).toEqual([{ languages: { mine: "de", theirs: "en" } }]),
    );
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("offers to choose both languages when none is set", () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.settings.languages = null)));
    expect(screen.getByRole("group", { name: "Languages" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Choose my language" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Choose the other language" })).toBeTruthy();
  });

  it("puts the menu in the element the window fits", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const stack = screen.getByRole("toolbar").parentElement;
    await userEvent.click(screen.getByRole("button", { name: MINE }));
    expect(stack?.contains(screen.getByRole("listbox"))).toBe(true);
  });

  it("opens the menu above the bubble when the screen has no room under it", async () => {
    invokeMock.mockImplementation((command: string) =>
      Promise.resolve(command === "bubble_room" ? { above: 800, below: 0 } : undefined),
    );
    render(<BubbleWindow />);
    show(snapshot());
    const stack = screen.getByRole("toolbar").parentElement!;
    await userEvent.click(screen.getByRole("button", { name: MINE }));
    await waitFor(() => expect(stack.classList.contains("haut")).toBe(true));
    expect(stack.parentElement?.classList.contains("haut")).toBe(true);
    expect(screen.getByRole("listbox").closest(".bulle-panneau")?.classList.contains("above")).toBe(
      true,
    );

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(stack.classList.contains("haut")).toBe(false);
  });

  it("opens the menu under the bubble when its room is unknown", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const stack = screen.getByRole("toolbar").parentElement!;
    await userEvent.click(screen.getByRole("button", { name: MINE }));
    const panel = screen.getByRole("listbox").closest(".bulle-panneau")!;
    await waitFor(() => expect(panel.classList.contains("below")).toBe(true));
    expect(stack.classList.contains("haut")).toBe(false);
    expect(calls("bubble_room")).toHaveLength(1);
  });
});
