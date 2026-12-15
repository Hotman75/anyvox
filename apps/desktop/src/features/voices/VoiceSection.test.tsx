import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import type { VoiceInfo } from "../../ipc/voices";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { voice, VOICES } from "../../test/voices";
import { VoiceSection } from "./VoiceSection";

const chosen = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.settings.voiceInbound = { kind: "prebuilt", name: "test-zoe" };
    change(s);
  });
const section = (s: Snapshot, onOpenKey = () => {}, onOpenTryVoice = () => {}) => (
  <VoiceSection snapshot={s} onOpenKey={onOpenKey} onOpenTryVoice={onOpenTryVoice} />
);

/** Place of a request; its numbers are checked apart. */
const request = { page: expect.any(Number), number: expect.any(Number) };
const placeOf = (args: unknown) => (args as { request: { number: number } }).request.number;

interface Pending {
  /** The sound starts. */
  start: () => void;
  resolve: () => void;
  reject: (code: string) => void;
}
/** Previews asked for, ended by the tests. */
let previews: Pending[];
let list: () => Promise<VoiceInfo[]>;

/** Shows the section once the list had time to load. */
const show = async (ui: ReturnType<typeof section>) => {
  const view = render(ui);
  await act(async () => {});
  return view;
};
const openList = () => userEvent.click(screen.getByRole("button", { name: /^Chosen voice/ }));
const menu = () => within(screen.getByRole("dialog", { name: "List of voices" }));

describe("VoiceSection", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    previews = [];
    list = () => Promise.resolve(VOICES);
    invokeMock.mockImplementation((command, args) => {
      if (command === "voice_list") return list();
      if (command === "play_voice_preview") {
        const { onStart } = args as unknown as { onStart: { onmessage: (message: null) => void } };
        const start = () => onStart.onmessage(null);
        return new Promise<void>((resolve, reject) => previews.push({ start, resolve, reject }));
      }
      return Promise.resolve(undefined);
    });
  });

  it("saves nothing until a voice of the list is picked", async () => {
    await show(section(snapshot()));
    const own = screen.getByRole("radiogroup", { name: "Your translated voice" });
    await userEvent.click(within(own).getByRole("radio", { name: "Pick a voice" }));
    expect(calls("set_voice")).toEqual([]);
    await userEvent.click(menu().getByRole("button", { name: /^Bob/ }));
    expect(calls("set_voice")).toEqual([
      { request, direction: "outbound", voice: { kind: "prebuilt", name: "test-bob" } },
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("goes back to the speaker's own voice", async () => {
    await show(section(chosen()));
    await userEvent.click(screen.getByRole("radio", { name: "Their voice" }));
    expect(calls("set_voice")).toEqual([
      { request, direction: "inbound", voice: { kind: "reproduced" } },
    ]);
  });

  it("searches the list, filters it by gender and describes each voice", async () => {
    await show(section(chosen()));
    await openList();
    expect(menu().getByText("Female · Calm and warm")).toBeTruthy();
    expect(menu().getByRole("button", { name: /^Zoé/, pressed: true })).toBeTruthy();
    await userEvent.click(menu().getByRole("radio", { name: "Male" }));
    expect(menu().getAllByRole("listitem")).toHaveLength(1);
    await userEvent.click(menu().getByRole("radio", { name: "All" }));
    await userEvent.type(menu().getByRole("textbox"), "warm");
    expect(menu().getAllByRole("listitem")).toHaveLength(1);
    await userEvent.type(menu().getByRole("textbox"), "zzz");
    expect(menu().getByText("No voice matches.")).toBeTruthy();
  });

  it("offers each direction the voices of the language it is said in", async () => {
    list = () =>
      Promise.resolve([
        voice("paris", { languageCode: "fr-FR" }),
        voice("boston", { languageCode: "en-US" }),
      ]);
    const speaking = (theirs: string) =>
      snapshot((s) => {
        s.settings.languages = { mine: "fr", theirs };
        s.settings.voiceOutbound = { kind: "prebuilt", name: "gone" };
        s.settings.voiceInbound = { kind: "prebuilt", name: "gone" };
      });
    const lines = () => menu().getAllByRole("listitem").map((line) => line.textContent);
    const pickers = () => screen.getAllByRole("button", { name: /^Chosen voice/ });
    const { rerender } = await show(section(speaking("en")));
    await userEvent.click(pickers()[0]!);
    expect(lines()).toEqual([expect.stringContaining("boston")]);
    await userEvent.click(menu().getByRole("button", { name: "Listen to boston" }));
    // Its line goes with the language: it stops.
    rerender(section(speaking("fr")));
    expect(lines()).toEqual([expect.stringContaining("paris")]);
    expect(calls("stop_voice_preview")).toHaveLength(1);
    // No voice for this one: all of them, and it is told.
    rerender(section(speaking("da")));
    expect(lines()).toHaveLength(2);
    expect(menu().getByText(/No voice is made for this language \(Danish\)/)).toBeTruthy();
    await userEvent.click(pickers()[1]!);
    expect(lines()).toEqual([expect.stringContaining("paris")]);
  });

  describe("favorites", () => {
    const starring = (...names: string[]) =>
      chosen((s) => (s.settings.favoriteVoices = names));
    const star = (name: string) => menu().getAllByRole("button", { name: `Favorite: ${name}` });
    const favorites = () =>
      within(menu().getByRole("list", { name: "Favorites" }))
        .getAllByRole("listitem")
        .map((line) => line.querySelector("b")?.textContent);

    it("stars a voice, listed first at once, without choosing it nor closing", async () => {
      await show(section(chosen()));
      await openList();
      expect(menu().queryByText("Favorites")).toBeNull();
      await userEvent.click(star("Bob")[0]!);
      expect(calls("set_favorite_voices")).toEqual([{ names: ["test-bob"] }]);
      expect(calls("set_voice")).toEqual([]);
      expect(favorites()).toEqual(["Bob"]);
      // Still among all the voices.
      expect(star("Bob").map((b) => b.getAttribute("aria-pressed"))).toEqual(["true", "true"]);
    });

    it("keeps the user's order, follows the gender filter and gives way to a search", async () => {
      await show(section(starring("test-zoe", "gone", "test-bob")));
      await openList();
      expect(favorites()).toEqual(["Zoé", "Bob"]);
      await userEvent.click(menu().getByRole("radio", { name: "Male" }));
      expect(favorites()).toEqual(["Bob"]);
      await userEvent.type(menu().getByRole("textbox"), "bob");
      expect(menu().queryByText("Favorites")).toBeNull();
      expect(star("Bob")).toHaveLength(1);
    });

    it("keeps the focus in the list when a favorite is taken out", async () => {
      await show(section(starring("test-zoe", "test-bob")));
      await openList();
      await userEvent.click(star("Bob")[0]!);
      expect(calls("set_favorite_voices")).toEqual([{ names: ["test-zoe"] }]);
      expect(favorites()).toEqual(["Zoé"]);
      expect(document.activeElement).toBe(menu().getByRole("textbox"));
    });

    it("keeps playing a favorite past the fifty voices shown", async () => {
      list = () => Promise.resolve(Array.from({ length: 120 }, (_, i) => voice(`v${100 + i}`)));
      await show(section(starring("v219")));
      await openList();
      await userEvent.click(menu().getByRole("button", { name: "Listen to v219" }));
      expect(calls("stop_voice_preview")).toEqual([]);
    });

    it("keeps a second star while the engine only tells the first", async () => {
      const { rerender } = await show(section(chosen()));
      await openList();
      await userEvent.click(star("Bob")[0]!);
      await userEvent.click(star("Zoé")[0]!);
      rerender(section(starring("test-bob")));
      expect(favorites()).toEqual(["Bob", "Zoé"]);
      rerender(section(starring("test-bob", "test-zoe")));
      expect(favorites()).toEqual(["Bob", "Zoé"]);
      // Changed elsewhere: the engine's list is shown.
      rerender(section(starring("test-zoe")));
      expect(favorites()).toEqual(["Zoé"]);
    });

    it("drops the refusal once a favorite is taken out", async () => {
      const many = ["test-zoe", ...Array.from({ length: 49 }, (_, i) => `v${i}`)];
      await show(section(starring(...many)));
      await openList();
      await userEvent.click(star("Bob")[0]!);
      expect(screen.getByRole("alert")).toBeTruthy();
      await userEvent.click(star("Zoé")[0]!);
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("refuses one too many, and gives the saved list back when not saved", async () => {
      const many = Array.from({ length: 50 }, (_, i) => `v${i}`);
      const { rerender } = await show(section(starring(...many)));
      await openList();
      await userEvent.click(star("Bob")[0]!);
      expect(calls("set_favorite_voices")).toEqual([]);
      expect(screen.getByRole("alert").textContent).toBe(i18n.t("errors.favorite_voices_full"));
      rerender(section(starring("test-zoe")));
      invokeMock.mockImplementation(() => Promise.reject("settings_unavailable"));
      await userEvent.click(star("Bob")[0]!);
      expect(screen.getByRole("alert").textContent).toBe(i18n.t("errors.settings_unavailable"));
      expect(favorites()).toEqual(["Zoé"]);
    });
  });

  it("moves in the list with the arrows and closes it with Escape", async () => {
    await show(section(chosen()));
    await openList();
    // The chosen voice comes first.
    await userEvent.keyboard("{ArrowDown}");
    expect(document.activeElement?.textContent).toContain("Zoé");
    await userEvent.keyboard("{ArrowDown}");
    expect(document.activeElement?.textContent).toContain("Bob");
    await userEvent.keyboard("{ArrowUp}{ArrowUp}");
    expect(document.activeElement).toBe(menu().getByRole("textbox"));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: /^Chosen voice/ }));
  });

  it("closes the list where scrolling answers a promise, as recent WebViews do", async () => {
    const scroll = vi.fn(() => Promise.resolve());
    const prototype = Element.prototype as { scrollIntoView?: unknown };
    const before = prototype.scrollIntoView;
    prototype.scrollIntoView = scroll;
    try {
      await show(section(chosen()));
      await openList();
      await userEvent.keyboard("{Escape}");
      expect(scroll).toHaveBeenCalled();
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(screen.getByRole("button", { name: /^Chosen voice/ })).toBeTruthy();
    } finally {
      prototype.scrollIntoView = before;
    }
  });

  it("shows fifty voices at most, and says there are more", async () => {
    list = () => Promise.resolve(Array.from({ length: 120 }, (_, i) => voice(`v${i}`)));
    await show(section(chosen()));
    await openList();
    expect(menu().getAllByRole("listitem")).toHaveLength(50);
    expect(menu().getByText("50 voices shown out of 120: refine your search.")).toBeTruthy();
  });

  it("plays one voice at a time; a second press stops it", async () => {
    await show(section(chosen()));
    await userEvent.click(screen.getByRole("button", { name: "Listen to Zoé" }));
    expect(calls("play_voice_preview")).toEqual([
      { request, direction: "inbound", voice: "test-zoe", onStart: expect.anything() },
    ]);
    await openList();
    await userEvent.click(menu().getByRole("button", { name: "Listen to Bob" }));
    // The first one ends, replaced: the second still plays.
    await act(async () => previews[1]!.start());
    await act(async () => previews[0]!.resolve());
    expect(screen.getAllByRole("button", { name: /^Stop / })).toHaveLength(1);
    await userEvent.click(menu().getByRole("button", { name: "Stop Bob" }));
    expect(calls("stop_voice_preview")).toHaveLength(1);
    expect(screen.queryByRole("button", { name: /^Stop / })).toBeNull();
  });

  it("tells a voice being prepared from one playing; both can be ended", async () => {
    await show(section(chosen()));
    const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
    await press("Listen to Zoé");
    const preparing = screen.getByRole("button", { name: "Cancel listening to Zoé" });
    expect(preparing.getAttribute("aria-busy")).toBe("true");
    await press("Cancel listening to Zoé");
    expect(calls("stop_voice_preview")).toHaveLength(1);
    // Too late: it was cancelled.
    await act(async () => previews[0]!.start());
    expect(screen.getByRole("button", { name: "Listen to Zoé" })).toBeTruthy();
    await press("Listen to Zoé");
    await act(async () => previews[1]!.start());
    const playing = screen.getByRole("button", { name: "Stop Zoé" });
    expect(playing.getAttribute("aria-busy")).toBe("false");
    await press("Stop Zoé");
    expect(calls("stop_voice_preview")).toHaveLength(2);
  });

  it("numbers the requests in the order they are made", async () => {
    await show(section(chosen()));
    const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
    await press("Listen to Zoé");
    await press("Cancel listening to Zoé");
    await press("Listen to Zoé");
    const [first, second] = calls("play_voice_preview").map(placeOf);
    const [stop] = calls("stop_voice_preview").map(placeOf);
    expect(first).toBeLessThan(stop!);
    expect(stop).toBeLessThan(second!);
  });

  it("stops a voice whose button goes away with the list", async () => {
    await show(section(chosen()));
    await openList();
    await userEvent.click(menu().getByRole("button", { name: "Listen to Bob" }));
    await userEvent.keyboard("{Escape}");
    expect(calls("stop_voice_preview")).toHaveLength(1);
  });

  it("stops a voice hidden by the search, not the chosen one", async () => {
    await show(section(chosen()));
    await openList();
    await userEvent.click(menu().getByRole("button", { name: "Listen to Bob" }));
    await userEvent.type(menu().getByRole("textbox"), "zzz");
    expect(calls("stop_voice_preview")).toHaveLength(1);
    await userEvent.clear(menu().getByRole("textbox"));
    await userEvent.click(menu().getByRole("button", { name: "Listen to Zoé" }));
    await userEvent.type(menu().getByRole("textbox"), "zzz");
    expect(calls("stop_voice_preview")).toHaveLength(1);
  });

  it("keeps playing the latest choice when an earlier one fails late", async () => {
    const saves: ((code: string) => void)[] = [];
    const usual = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((command, args) =>
      command === "set_voice"
        ? new Promise((_, reject) => saves.push(reject))
        : usual(command, args),
    );
    await show(section(snapshot((s) => (s.settings.voiceInbound = { kind: "prebuilt", name: "gone" }))));
    await openList();
    await userEvent.click(menu().getByRole("button", { name: /^Bob/ }));
    await openList();
    await userEvent.click(menu().getByRole("button", { name: "Listen to Zoé" }));
    await userEvent.click(menu().getByRole("button", { name: /^Zoé/ }));
    await act(async () => saves[0]!("settings_unavailable"));
    expect(calls("stop_voice_preview")).toEqual([]);
    await act(async () => saves[1]!("settings_unavailable"));
    expect(calls("stop_voice_preview")).toHaveLength(1);
  });

  it("keeps playing the chosen voice when the list closes", async () => {
    await show(section(chosen()));
    await openList();
    await userEvent.click(menu().getByRole("button", { name: "Listen to Zoé" }));
    await userEvent.keyboard("{Escape}");
    expect(calls("stop_voice_preview")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Cancel listening to Zoé" })).toBeTruthy();
  });

  it("keeps playing the voice just picked, unless it could not be saved", async () => {
    await show(section(chosen()));
    const pickWhilePlaying = async () => {
      await openList();
      await userEvent.click(menu().getByRole("button", { name: "Listen to Bob" }));
      await userEvent.click(menu().getByRole("button", { name: /^Bob/ }));
    };
    await pickWhilePlaying();
    expect(calls("stop_voice_preview")).toHaveLength(0);
    await act(async () => previews[0]!.resolve());
    const answer = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((command, ...rest) =>
      command === "set_voice" ? Promise.reject("network") : answer(command, ...rest),
    );
    await pickWhilePlaying();
    expect(calls("stop_voice_preview")).toHaveLength(1);
  });

  it("stops the voice when going back to the speaker's own", async () => {
    await show(section(chosen()));
    await userEvent.click(screen.getByRole("button", { name: "Listen to Zoé" }));
    await userEvent.click(screen.getByRole("radio", { name: "Their voice" }));
    expect(calls("stop_voice_preview")).toHaveLength(1);
  });

  it("takes the focus only when opened by its button, and closes when it leaves", async () => {
    await show(section(snapshot()));
    const own = screen.getByRole("radiogroup", { name: "Your translated voice" });
    await userEvent.click(within(own).getByRole("radio", { name: "Pick a voice" }));
    expect(document.activeElement).not.toBe(menu().getByRole("textbox"));
    await openList();
    expect(screen.queryByRole("dialog")).toBeNull();
    await openList();
    expect(document.activeElement).toBe(menu().getByRole("textbox"));
    const other = screen.getByRole("button", { name: "Try my voice" });
    act(() => other.focus());
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(other);
  });

  it("tells that the saved voice is no longer in the list", async () => {
    list = () => Promise.resolve(VOICES.filter((v) => v.name !== "test-zoe"));
    await show(section(chosen()));
    expect(screen.getByText(i18n.t("voices.notListed", { voice: "test-zoe" }))).toBeTruthy();
    const listen = screen.getByRole("button", { name: "Listen to test-zoe" });
    expect((listen as HTMLButtonElement).disabled).toBe(true);
  });

  it("shows a finished preview as stopped, and stops one under way when left", async () => {
    const { unmount } = await show(section(chosen()));
    await userEvent.click(screen.getByRole("button", { name: "Listen to Zoé" }));
    await act(async () => previews[0]!.resolve());
    await userEvent.click(screen.getByRole("button", { name: "Listen to Zoé" }));
    expect(calls("stop_voice_preview")).toHaveLength(0);
    unmount();
    expect(calls("stop_voice_preview")).toHaveLength(1);
  });

  it("says why a voice cannot be heard", async () => {
    await show(section(chosen()));
    const play = () => userEvent.click(screen.getByRole("button", { name: "Listen to Zoé" }));
    await play();
    await act(async () => previews[0]!.reject("voice_unknown"));
    expect(screen.getByRole("alert").textContent).toBe("The service refuses to play this voice.");
    await play();
    await act(async () => previews[1]!.reject("budget_reached"));
    expect(screen.getByRole("alert").textContent).toBe(i18n.t("errors.budget_reached"));
    await play();
    await act(async () => previews[2]!.reject("configuration_rejected"));
    expect(screen.getByRole("alert").textContent).toBe(i18n.t("voices.previewRefused"));
  });

  it("keeps the choice on screen while loading, then after an error with a retry", async () => {
    let fail: (code: string) => void = () => {};
    list = () => new Promise((_, reject) => (fail = reject));
    await show(section(chosen()));
    await openList();
    expect(menu().getByText("Loading the voices…")).toBeTruthy();
    await act(async () => fail("network"));
    expect(screen.getByRole("alert").textContent).toContain(i18n.t("errors.network"));
    const picker = screen.getByRole("button", { name: "Chosen voice test-zoe" });
    expect((picker as HTMLButtonElement).disabled).toBe(true);
    list = () => Promise.resolve(VOICES);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("button", { name: "Chosen voice Zoé" })).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("asks for a key before anything, the choice still shown", async () => {
    const openKey = vi.fn();
    await show(section(chosen((s) => (s.apiKeyPresent = false)), openKey));
    expect(calls("voice_list")).toEqual([]);
    expect(screen.getByRole("button", { name: "Chosen voice test-zoe" })).toBeTruthy();
    const listen = screen.getByRole("button", { name: "Listen to test-zoe" });
    expect((listen as HTMLButtonElement).disabled).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: "Add a key" }));
    expect(openKey).toHaveBeenCalledOnce();
  });

  it("loads the list again when the key in use changes", async () => {
    const { rerender } = await show(section(chosen()));
    rerender(section(chosen()));
    await act(async () => {});
    expect(calls("voice_list")).toHaveLength(1);
    rerender(section(chosen((s) => (s.apiKeys = { free: true, paid: true, active: "paid" }))));
    await act(async () => {});
    expect(calls("voice_list")).toHaveLength(2);
  });

  it("says once that listening uses the key, without any amount", async () => {
    const { container, rerender } = await show(section(chosen()));
    expect(screen.getAllByText(/counts a little towards your key/)).toHaveLength(1);
    expect(container.textContent).not.toMatch(/\$|cost/);
    rerender(section(chosen((s) => (s.apiKeys.active = "paid"))));
    await act(async () => {});
    expect(screen.getByText(/a tiny cost/)).toBeTruthy();
  });

  it("tells about the same language on both sides and leads to try my voice", async () => {
    const tryVoice = vi.fn();
    const same = chosen((s) => (s.settings.languages = { mine: "fr", theirs: "fr" }));
    await show(section(same, undefined, tryVoice));
    expect(screen.getByText(i18n.t("call.sameLanguage"))).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Try my voice" }));
    expect(tryVoice).toHaveBeenCalledOnce();
  });

  it("shows why a choice was not saved", async () => {
    await show(section(chosen()));
    invokeMock.mockImplementation(() => Promise.reject("voice_unknown"));
    await openList();
    await userEvent.click(menu().getByRole("button", { name: /^Bob/ }));
    expect((await screen.findByRole("alert")).textContent).toBe(i18n.t("errors.voice_unknown"));
  });
});
