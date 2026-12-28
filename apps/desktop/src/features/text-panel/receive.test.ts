import { describe, expect, it } from "vitest";
import { calls } from "../../test/tauri";
import { bandActive, chooseReceivedAs, toggleSubtitles, toggleTextPanel } from "./receive";

const received = (then: readonly string[]) => then.map((r) => ({ received: r }));

describe("text panel, subtitle band and what is received", () => {
  it.each([
    // Shown: there is text to read. Hidden: the voice is back.
    { receivedAs: "voice", textPanelOpen: false, subtitlesShown: false, then: ["voiceAndText"] },
    { receivedAs: "text", textPanelOpen: true, subtitlesShown: false, then: ["voiceAndText"] },
    { receivedAs: "voiceAndText", textPanelOpen: true, subtitlesShown: false, then: [] },
    { receivedAs: "voice", textPanelOpen: true, subtitlesShown: false, then: [] },
    // The band still shows the text.
    { receivedAs: "text", textPanelOpen: true, subtitlesShown: true, then: [] },
  ] as const)(
    "toggles the panel from $receivedAs, open: $textPanelOpen, band: $subtitlesShown",
    async ({ then, ...current }) => {
      await toggleTextPanel(current);
      expect(calls("set_received_as")).toEqual(received(then));
      expect(calls("set_text_panel_open")).toEqual([{ open: !current.textPanelOpen }]);
    },
  );

  it.each([
    { receivedAs: "voice", textPanelOpen: false, subtitlesShown: false, then: ["voiceAndText"], shown: true },
    // Asked for earlier, but hidden by the voice alone: it comes back.
    { receivedAs: "voice", textPanelOpen: false, subtitlesShown: true, then: ["voiceAndText"], shown: true },
    { receivedAs: "text", textPanelOpen: true, subtitlesShown: false, then: [], shown: true },
    { receivedAs: "text", textPanelOpen: true, subtitlesShown: true, then: [], shown: false },
    { receivedAs: "text", textPanelOpen: false, subtitlesShown: true, then: ["voiceAndText"], shown: false },
    { receivedAs: "voiceAndText", textPanelOpen: false, subtitlesShown: true, then: [], shown: false },
  ] as const)(
    "toggles the band from $receivedAs, open: $textPanelOpen, band: $subtitlesShown",
    async ({ then, shown, ...current }) => {
      await toggleSubtitles(current);
      expect(calls("set_received_as")).toEqual(received(then));
      expect(calls("set_subtitles_shown")).toEqual([{ shown }]);
      expect(calls("set_text_panel_open")).toEqual([]);
    },
  );

  it("counts the band only when there is text to show in it", () => {
    expect(bandActive({ receivedAs: "voice", subtitlesShown: true })).toBe(false);
    expect(bandActive({ receivedAs: "text", subtitlesShown: true })).toBe(true);
    expect(bandActive({ receivedAs: "text", subtitlesShown: false })).toBe(false);
  });

  it("shows the panel when text is asked for, and leaves it for the voice", async () => {
    const band = { subtitlesShown: false };
    await chooseReceivedAs("text", { receivedAs: "voice", textPanelOpen: false, ...band });
    expect(calls("set_text_panel_open")).toEqual([{ open: true }]);
    await chooseReceivedAs("voice", { receivedAs: "text", textPanelOpen: true, ...band });
    expect(calls("set_text_panel_open")).toHaveLength(1);
    expect(calls("set_received_as")).toEqual(received(["text", "voice"]));
  });

  it("does not open the panel when the band shows the text", async () => {
    await chooseReceivedAs("text", {
      receivedAs: "voice",
      textPanelOpen: false,
      subtitlesShown: true,
    });
    expect(calls("set_text_panel_open")).toEqual([]);
    expect(calls("set_received_as")).toEqual(received(["text"]));
  });
});
