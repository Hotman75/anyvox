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

interface Pending {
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
    invokeMock.mockImplementation((command) => {
      if (command === "voice_list") return list();
      if (command === "play_voice_preview") {
        return new Promise<void>((resolve, reject) => previews.push({ resolve, reject }));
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
      { direction: "outbound", voice: { kind: "prebuilt", name: "test-bob" } },
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("goes back to the speaker's own voice", async () => {
    await show(section(chosen()));
    await userEvent.click(screen.getByRole("radio", { name: "Their voice" }));
    expect(calls("set_voice")).toEqual([{ direction: "inbound", voice: { kind: "reproduced" } }]);
  });

  it("searches the list, filters it by gender and describes each voice", async () => {
    await show(section(chosen()));
    await openList();
    expect(menu().getByText("Female · Calm and warm")).toBeTruthy();
    expect(menu().getByRole("button", { name: /^Zoé/, pressed: true })).toBeTruthy();
    await userEvent.click(menu().getByRole("radio", { name: "Male" }));
    expect(menu().getAllByRole("listitem")).toHaveLength(1);
    await userEvent.click(menu().getByRole("radio", { name: "All" }));
    await userEvent.type(menu().getByRole("textbox"), "spanish");
    expect(menu().getAllByRole("listitem")).toHaveLength(1);
    await userEvent.type(menu().getByRole("textbox"), "zzz");
    expect(menu().getByText("No voice matches.")).toBeTruthy();
  });

  it("moves in the list with the arrows and closes it with Escape", async () => {
    await show(section(chosen()));
    await openList();
    await userEvent.keyboard("{ArrowDown}{ArrowDown}");
    expect(document.activeElement?.textContent).toContain("test-ana");
    await userEvent.keyboard("{ArrowUp}{ArrowUp}");
    expect(document.activeElement).toBe(menu().getByRole("textbox"));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: /^Chosen voice/ }));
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
    expect(calls("play_voice_preview")).toEqual([{ direction: "inbound", voice: "test-zoe" }]);
    await openList();
    await userEvent.click(menu().getByRole("button", { name: "Listen to Bob" }));
    // The first one ends, replaced: the second still plays.
    await act(async () => previews[0]!.resolve());
    expect(screen.getAllByRole("button", { name: /^Stop / })).toHaveLength(1);
    await userEvent.click(menu().getByRole("button", { name: "Stop Bob" }));
    expect(calls("stop_voice_preview")).toHaveLength(1);
    expect(screen.queryByRole("button", { name: /^Stop / })).toBeNull();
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
    expect(screen.getAllByText(/uses a little of your key/)).toHaveLength(1);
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
