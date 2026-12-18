import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { SeparationSetup, Snapshot } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock, listenMock } from "../../test/tauri";
import { PeopleStep } from "./PeopleStep";

const OFFERED: SeparationSetup = { downloadBytes: 45_534_893, progress: null, error: null };

let handler: ((event: { payload: SeparationSetup }) => void) | null = null;
const tell = (change: Partial<SeparationSetup>) =>
  act(() => handler!({ payload: { ...OFFERED, ...change } }));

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
const show = async (change?: (s: Snapshot) => void) => {
  render(step(change));
  await screen.findByText("One voice per person");
};
const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;

describe("PeopleStep", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    onNext.mockReset();
    listenMock.mockImplementation((_channel, h) => {
      handler = h as never;
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "separation_setup_status" ? OFFERED : undefined),
    );
  });

  it("explains it with its size, and turns nothing on by itself", async () => {
    await show();
    expect(screen.getByText(/Up to 4 people.*46 MB/)).toBeTruthy();
    expect(button("Download and turn on")).toBeTruthy();
    await userEvent.click(button("Not now"));
    expect(onNext).toHaveBeenCalledTimes(1);
    expect(calls("install_separation")).toEqual([]);
  });

  it("downloads its files, and lets go on meanwhile", async () => {
    await show();
    await userEvent.click(button("Download and turn on"));
    expect(calls("install_separation")).toHaveLength(1);
    tell({ progress: 30 });
    expect(screen.getByRole("progressbar").getAttribute("value")).toBe("30");
    expect(screen.queryByRole("button", { name: "Download and turn on" })).toBeNull();
    await userEvent.click(button("Continue"));
    expect(onNext).toHaveBeenCalledTimes(1);
  });

  it("says why the download failed, to try again", async () => {
    await show();
    tell({ error: "separation_unreachable" });
    expect(screen.getByRole("alert").textContent).toMatch(/internet connection/);
    await userEvent.click(button("Try again"));
    expect(calls("install_separation")).toHaveLength(1);
  });

  it("only turns on what is already there", async () => {
    await show((s) => (s.people.available = true));
    await userEvent.click(button("Turn on"));
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }]);
    expect(calls("install_separation")).toEqual([]);
  });

  it("shows that it is already on, and goes on", async () => {
    await show((s) => {
      s.people.available = true;
      s.settings.voicePerPerson = true;
    });
    expect(screen.getByText(/turned on/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Turn on" })).toBeNull();
    expect(button("Continue")).toBeTruthy();
  });
});
