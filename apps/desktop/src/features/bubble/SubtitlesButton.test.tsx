import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Settings } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { SubtitlesButton } from "./SubtitlesButton";

const show = (change: Partial<Settings>) => {
  const base = snapshot();
  useEngine.setState({ snapshot: { ...base, settings: { ...base.settings, ...change } } });
  render(<SubtitlesButton />);
};
const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));

describe("SubtitlesButton", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("shows the band, asking for the text when only the voice is received", async () => {
    show({ receivedAs: "voice", subtitlesShown: false });
    await press("Show the text of the translation");
    expect(calls("set_received_as")).toHaveLength(1);
    expect(calls("set_subtitles_shown")).toEqual([{ shown: true }]);
  });

  it("hides the band, bringing the voice back when nothing else shows the text", async () => {
    show({ receivedAs: "text", subtitlesShown: true, textPanelOpen: false });
    await press("Hide the text of the translation");
    expect(calls("set_received_as")).toHaveLength(1);
    expect(calls("set_subtitles_shown")).toEqual([{ shown: false }]);
  });
});
