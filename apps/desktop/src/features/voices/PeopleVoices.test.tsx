import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { VoiceSection } from "./VoiceSection";

const section = (change: (s: Snapshot) => void = () => {}) => (
  <VoiceSection
    snapshot={snapshot((s) => {
      s.settings.voicePerPerson = true;
      change(s);
    })}
    onOpenKey={() => {}}
    onOpenTryVoice={() => {}}
  />
);
const row = (person: number) =>
  within(screen.getByText(`Person ${person}`).closest(".ligne") as HTMLElement);

describe("PeopleVoices", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "voice_list" ? [] : undefined),
    );
  });

  it("shows a voice per person only while the option is on", () => {
    const view = render(section((s) => (s.settings.voicePerPerson = false)));
    expect(screen.queryByText("Person 1")).toBeNull();
    view.rerender(section());
    for (const person of [1, 2, 3, 4]) expect(row(person).getByText("Suggested voice")).toBeTruthy();
    // The single voice stays, and says when it is used.
    expect(screen.getByText(/only used if Anyvox goes back to a single voice/)).toBeTruthy();
  });

  it("goes back to the suggested voice of one person", async () => {
    render(
      section((s) => {
        const mine = { kind: "prebuilt", name: "Other" } as const;
        s.settings.peopleVoices = [null, mine, null, null];
        s.peopleVoices[1] = mine;
      }),
    );
    expect(row(1).queryByRole("button", { name: "Back to the suggested voice" })).toBeNull();
    await userEvent.click(row(2).getByRole("button", { name: "Back to the suggested voice" }));
    expect(calls("set_person_voice")).toEqual([
      { request: expect.anything(), person: 1, voice: null },
    ]);
  });

  it("tells when two people have the same voice", () => {
    const view = render(section());
    expect(screen.queryByText(/Two people have the same voice/)).toBeNull();
    view.rerender(section((s) => (s.peopleVoices[2] = s.peopleVoices[0])));
    expect(screen.getByText(/Two people have the same voice/)).toBeTruthy();
  });
});
