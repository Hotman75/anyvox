import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Settings } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { SubtitleRows } from "./SubtitleRows";

const show = (change: Partial<Settings>) =>
  render(
    <SubtitleRows settings={{ ...snapshot().settings, ...change }} run={(c) => void c} />,
  );
const toggle = (name: string) => screen.queryByRole("switch", { name });

describe("SubtitleRows", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("turns the band on, with its options only then", async () => {
    show({ receivedAs: "voiceAndText" });
    expect(toggle("Always on top")).toBeNull();
    await userEvent.click(toggle("Subtitle band")!);
    expect(calls("set_subtitles_shown")).toEqual([{ shown: true }]);
  });

  it("is off while only the voice is received", () => {
    show({ receivedAs: "voice", subtitlesShown: true });
    expect(toggle("Subtitle band")!.getAttribute("aria-checked")).toBe("false");
  });

  it("changes the options of the band", async () => {
    show({ receivedAs: "text", subtitlesShown: true });
    await userEvent.click(toggle("Always on top")!);
    await userEvent.click(toggle("Also show what I say")!);
    expect(calls("set_subtitles_pinned")).toEqual([{ pinned: false }]);
    expect(calls("set_subtitles_own_words")).toEqual([{ shown: true }]);
  });
});
