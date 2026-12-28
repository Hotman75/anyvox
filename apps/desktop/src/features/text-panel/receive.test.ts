import { describe, expect, it } from "vitest";
import { calls } from "../../test/tauri";
import { chooseReceivedAs, toggleTextPanel } from "./receive";

describe("text panel and what is received", () => {
  it.each([
    // Shown: there is text to read. Hidden: the voice is back.
    { receivedAs: "voice", textPanelOpen: false, then: ["voiceAndText"] },
    { receivedAs: "text", textPanelOpen: true, then: ["voiceAndText"] },
    { receivedAs: "voiceAndText", textPanelOpen: true, then: [] },
    { receivedAs: "voice", textPanelOpen: true, then: [] },
  ] as const)("toggles from $receivedAs, open: $textPanelOpen", async ({ then, ...current }) => {
    await toggleTextPanel(current);
    expect(calls("set_received_as")).toEqual(then.map((received) => ({ received })));
    expect(calls("set_text_panel_open")).toEqual([{ open: !current.textPanelOpen }]);
  });

  it("shows the panel when text is asked for, and leaves it for the voice", async () => {
    await chooseReceivedAs("text", { receivedAs: "voice", textPanelOpen: false });
    expect(calls("set_text_panel_open")).toEqual([{ open: true }]);
    await chooseReceivedAs("voice", { receivedAs: "text", textPanelOpen: true });
    expect(calls("set_text_panel_open")).toHaveLength(1);
    expect(calls("set_received_as")).toEqual([{ received: "text" }, { received: "voice" }]);
  });
});
