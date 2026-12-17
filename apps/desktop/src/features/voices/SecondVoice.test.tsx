import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { VOICES } from "../../test/voices";
import { VoiceSection } from "./VoiceSection";

const show = async (change: (s: Snapshot) => void = () => {}) => {
  const s = snapshot((s) => {
    s.settings.separateVoices = true;
    change(s);
  });
  render(<VoiceSection snapshot={s} onOpenKey={() => {}} onOpenTryVoice={() => {}} />);
  await act(async () => {});
};
const group = () => screen.queryByRole("radiogroup", { name: "The second person's translated voice" });
const SAME = /Both people have the same voice/;

describe("the second person's voice", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "voice_list" ? VOICES : undefined),
    );
  });

  it("is asked for only when voices are separated", async () => {
    await show((s) => (s.settings.separateVoices = false));
    expect(group()).toBeNull();
  });

  it("is chosen on its own, heard in the language the user hears", async () => {
    await show();
    await userEvent.click(within(group()!).getByRole("radio", { name: "Pick a voice" }));
    const menu = within(screen.getByRole("dialog", { name: "List of voices" }));
    await userEvent.click(menu.getAllByRole("button", { name: "Listen to Bob" })[0]!);
    expect(calls("play_voice_preview")).toEqual([
      expect.objectContaining({ direction: "inbound", voice: "test-bob" }),
    ]);
    await userEvent.click(menu.getByRole("button", { name: /^Bob/ }));
    expect(calls("set_second_voice")).toEqual([
      { request: expect.anything(), voice: { kind: "prebuilt", name: "test-bob" } },
    ]);
    expect(calls("set_voice")).toEqual([]);
  });

  it("tells when both people would have the same one", async () => {
    await show((s) => {
      s.settings.voiceInbound = { kind: "prebuilt", name: "test-bob" };
      s.settings.voiceSecond = { kind: "prebuilt", name: "test-bob" };
    });
    expect(screen.getByText(SAME)).toBeTruthy();
  });

  it("says nothing when each person keeps their own", async () => {
    await show();
    expect(screen.queryByText(SAME)).toBeNull();
  });
});
