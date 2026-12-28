import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { ReceivedAs, TextLine } from "../../ipc/types";
import { useText } from "../../state/text";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { TextPanel } from "./TextPanel";

const LINES: TextLine[] = [
  { id: 1, direction: "inbound", translated: "How are you?", spoken: "" },
  { id: 2, direction: "outbound", translated: "Fine, thanks.", spoken: "Bien, merci." },
];

function show(receivedAs: ReceivedAs, lines: TextLine[]) {
  const s = snapshot();
  render(
    <TextPanel snapshot={{ ...s, settings: { ...s.settings, receivedAs, textPanelOpen: true } }} />,
  );
  act(() => useText.setState({ lines }));
}

describe("TextPanel", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useText.setState({ lines: [] }));

  it("shows both sides, with the user's own words", () => {
    show("voiceAndText", LINES);
    const items = screen.getAllByRole("listitem");
    expect(items.map((i) => i.textContent)).toEqual(["How are you?", "Fine, thanks.Bien, merci."]);
    expect(screen.getByRole("img", { name: "The other person" })).toBeTruthy();
    expect(screen.getByRole("img", { name: "Me" })).toBeTruthy();
    expect(items[1]?.className).toContain("derniere");
  });

  it("explains itself while empty", () => {
    show("voiceAndText", []);
    expect(screen.queryByRole("listitem")).toBeNull();
    expect(screen.getByText(/Nothing is saved/)).toBeTruthy();
  });

  it("with the voice alone, leaves the others out and offers them", async () => {
    show("voice", LINES);
    expect(screen.queryByText("How are you?")).toBeNull();
    expect(screen.getByText("Fine, thanks.")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Show them too" }));
    expect(calls("set_received_as")).toEqual([{ received: "voiceAndText" }]);
  });

  it.each([
    { receivedAs: "voiceAndText", button: "Turn off the translated voice", then: "text" },
    { receivedAs: "voice", button: "Turn off the translated voice", then: "text" },
    { receivedAs: "text", button: "Turn on the translated voice", then: "voiceAndText" },
  ] as const)("silences or brings back the voice ($receivedAs)", async (c) => {
    show(c.receivedAs, []);
    await userEvent.click(screen.getByRole("button", { name: c.button }));
    expect(calls("set_received_as")).toEqual([{ received: c.then }]);
  });

  it("has no voice to silence when only the user is translated", () => {
    const s = snapshot((x) => void (x.settings.callScope = "mine"));
    render(<TextPanel snapshot={s} />);
    const button = screen.getByRole<HTMLButtonElement>("button", {
      name: "The other person is not translated in this mode",
    });
    expect(button.disabled).toBe(true);
  });

  it("puts the subtitles and the typed translation in their own windows", async () => {
    show("voiceAndText", []);
    const subtitles = screen.getByRole("button", { name: "Floating subtitles" });
    expect(subtitles.getAttribute("aria-pressed")).toBe("false");
    await userEvent.click(subtitles);
    expect(calls("set_subtitles_shown")).toEqual([{ shown: true }]);
    await userEvent.click(screen.getByRole("button", { name: "Floating typed translation" }));
    expect(calls("toggle_typed_window")).toHaveLength(1);
  });

  it("holds the window buttons", () => {
    show("voiceAndText", []);
    expect(screen.getByRole("button", { name: i18n.t("titleBar.close") })).toBeTruthy();
  });
});
