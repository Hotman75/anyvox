import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { SeparationSetup, Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { useSettingsPage } from "../../state/settingsPage";
import { LISTEN_ONLY } from "../../test/assembly";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { ModeWindow } from "./ModeWindow";

const show = async (change: (s: Snapshot) => void, setup?: SeparationSetup) => {
  invokeMock.mockImplementation((command) =>
    Promise.resolve(command === "separation_setup_status" ? setup : undefined),
  );
  const view = render(
    <ModeWindow
      snapshot={snapshot((s) => {
        s.devices.appCaptureSupported = true;
        s.people.available = true;
        change(s);
      })}
    />,
  );
  await act(async () => {});
  return view;
};
const toggle = () => screen.queryByRole("switch", { name: "One voice per person" });

describe("PeopleSwitch", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => {
    useEngine.setState({ fallbackDismissed: false });
    act(() => useSettingsPage.setState({ page: null }));
  });

  it("turns it on from a call, and off while translating", async () => {
    const view = await show(() => {});
    await userEvent.click(toggle()!);
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }]);
    view.unmount();
    await show((s) => {
      s.translationEnabled = true;
      s.settings.voicePerPerson = true;
    });
    expect(toggle()!.getAttribute("aria-checked")).toBe("true");
    await userEvent.click(toggle()!);
    expect(calls("set_voice_per_person").at(-1)).toEqual({ enabled: false });
  });

  it("is there in Listen, not where nobody else is heard", async () => {
    let view = await show((s) => {
      s.mode = "listen";
      s.assembly = { ...LISTEN_ONLY };
    });
    expect(toggle()).toBeTruthy();
    view.unmount();
    view = await show((s) => void (s.settings.callScope = "mine"));
    expect(toggle()).toBeNull();
    view.unmount();
    view = await show((s) => void (s.mode = "speak"));
    expect(toggle()).toBeNull();
    view.unmount();
    await show((s) => void (s.people.available = false));
    expect(toggle()).toBeNull();
  });

  it("leads to the settings while its files are to download", async () => {
    await show((s) => void (s.people.available = false), {
      downloadBytes: 45_534_893,
      progress: null,
      error: null,
    });
    expect(toggle()).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Download…" }));
    expect(useSettingsPage.getState().page).toBe("audio");
    expect(calls("install_separation")).toEqual([]);
  });

  it("can be turned off while its files are missing", async () => {
    await show(
      (s) => {
        s.people.available = false;
        s.settings.voicePerPerson = true;
      },
      { downloadBytes: 45_534_893, progress: null, error: null },
    );
    expect(screen.getByRole("button", { name: "Download…" })).toBeTruthy();
    await userEvent.click(toggle()!);
    expect(calls("set_voice_per_person")).toEqual([{ enabled: false }]);
  });

  it("is tried again without stopping the translation", async () => {
    await show((s) => {
      s.translationEnabled = true;
      s.settings.voicePerPerson = true;
      s.people = { available: true, state: "fellBack", fallback: "tooSlow" };
    });
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }]);
    expect(calls("set_translation_enabled")).toEqual([]);
  });
});
