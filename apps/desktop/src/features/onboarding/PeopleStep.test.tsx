import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { SeparationSetup, Snapshot, VoiceOption } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock, listenMock } from "../../test/tauri";
import { PeopleStep } from "./PeopleStep";

const SIZE: Record<VoiceOption, number> = {
  voicePerPerson: 45_534_893,
  separateVoices: 37_404_858,
};
const setup = (option: VoiceOption, change: Partial<SeparationSetup> = {}): SeparationSetup => ({
  option,
  downloadBytes: SIZE[option],
  progress: null,
  error: null,
  ...change,
});

let handlers: ((event: { payload: SeparationSetup }) => void)[] = [];
const tell = (payload: SeparationSetup) =>
  act(() => handlers.forEach((handler) => handler({ payload })));

const onNext = vi.fn();
const step = (change: (s: Snapshot) => void = () => {}) => (
  <PeopleStep
    snapshot={snapshot(change)}
    headingRef={null}
    attempt={(action) => void action}
    alert={null}
    onBack={() => {}}
    onNext={onNext}
  />
);
const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;
const card = (name: string) => screen.getByRole("radio", { name }) as HTMLInputElement;

describe("PeopleStep", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    onNext.mockReset();
    handlers = [];
    listenMock.mockImplementation((_channel, handler) => {
      handlers.push(handler as never);
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation((command, args) =>
      Promise.resolve(
        command === "separation_setup_status"
          ? setup((args as { option: VoiceOption }).option)
          : undefined,
      ),
    );
  });

  it("explains both options with their size, and chooses nothing", async () => {
    render(step());
    expect(await screen.findAllByRole("radio")).toHaveLength(2);
    expect(screen.getByText(/Up to 4 people.*46 MB/)).toBeTruthy();
    expect(screen.getByText(/doubled while they overlap.*37 MB/)).toBeTruthy();
    expect(card("One voice per person").checked).toBe(false);
    expect(card("Separate the voices").checked).toBe(false);
    expect(button("Download and turn on").disabled).toBe(true);
    await userEvent.click(button("Not now"));
    expect(onNext).toHaveBeenCalledTimes(1);
    expect(calls("install_separation")).toEqual([]);
  });

  it("downloads the one chosen, and lets go on meanwhile", async () => {
    render(step());
    await screen.findAllByRole("radio");
    await userEvent.click(card("One voice per person"));
    await userEvent.click(button("Download and turn on"));
    expect(calls("install_separation")).toEqual([{ option: "voicePerPerson" }]);
    tell(setup("voicePerPerson", { progress: 30 }));
    expect(screen.getByRole("progressbar").getAttribute("value")).toBe("30");
    expect(card("Separate the voices").disabled).toBe(true);
    await userEvent.click(button("Continue"));
    expect(onNext).toHaveBeenCalledTimes(1);
  });

  it("says why the download failed, to try again", async () => {
    render(step());
    await screen.findAllByRole("radio");
    await userEvent.click(card("Separate the voices"));
    tell(setup("separateVoices", { error: "separation_unreachable" }));
    expect(screen.getByRole("alert").textContent).toMatch(/internet connection/);
    expect(button("Try again").disabled).toBe(false);
  });

  it("only turns on what is already there", async () => {
    render(step((s) => (s.people.available = true)));
    await screen.findAllByRole("radio");
    await userEvent.click(card("One voice per person"));
    await userEvent.click(button("Turn on"));
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }]);
    expect(calls("install_separation")).toEqual([]);
  });

  it("shows the one already on, and goes on", async () => {
    render(
      step((s) => {
        s.people.available = true;
        s.settings.voicePerPerson = true;
      }),
    );
    await screen.findAllByRole("radio");
    expect(card("One voice per person").checked).toBe(true);
    expect(screen.queryByRole("button", { name: "Turn on" })).toBeNull();
    expect(button("Continue")).toBeTruthy();
  });
});
