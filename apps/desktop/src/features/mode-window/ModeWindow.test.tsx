import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { App, Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { useSettingsPage } from "../../state/settingsPage";
import { CALL_MINE, CALL_OTHER, LISTEN_ONLY, VOICE } from "../../test/assembly";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { ModeWindow } from "./ModeWindow";

// jsdom does not scroll: the menu keeps its active line in view.
Element.prototype.scrollIntoView = () => {};

const PLAYER: App = { id: "player", displayName: "Video player", isBrowser: false };
const BROWSER: App = { id: "web", displayName: "Web browser", isBrowser: true };

/** Shows `s` in the store and renders the window for it. */
function Bound() {
  const s = useEngine((st) => st.snapshot);
  return s ? <ModeWindow snapshot={s} /> : null;
}
const show = (s: Snapshot, lastError: string | null = null) =>
  act(() => useEngine.setState({ snapshot: s, lastError }));

const live = (s: Snapshot) => {
  s.translationEnabled = true;
  s.translationElapsedMs = 754_000;
  s.outbound.state = { name: "streaming", blockCause: null };
  s.outbound.output = "translation";
};

const listening = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.mode = "listen";
    s.assembly = { ...LISTEN_ONLY };
    s.devices.apps = [BROWSER, PLAYER];
    change(s);
  });

const speaking = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.mode = "speak";
    s.assembly = {
      voice: { ...VOICE, output: { kind: "device", deviceId: null }, alwaysOn: false },
      listen: null,
    };
    change(s);
  });

describe("ModeWindow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() =>
    useEngine.setState({ snapshot: null, lastError: null, appMissingDismissed: false, untranslatedDismissed: false }),
  );

  it("says nothing of a remembered application that is closed until translating", async () => {
    render(<Bound />);
    show(listening((s) => void (s.inbound.appMissing = true)));
    expect(screen.queryByRole("alert")).toBeNull();
    show(
      listening((s) => {
        s.translationEnabled = true;
        s.inbound.appMissing = true;
      }),
    );
    expect(screen.getByText("This application is not playing sound.")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: i18n.t("common.dismiss") }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  describe("past usage missing under a cap that stops", () => {
    const capped = (change: (s: Snapshot) => void = () => {}) =>
      snapshot((s) => {
        s.apiKeys = { free: true, paid: true, active: "paid" };
        s.settings.stopAtCap = true;
        s.settings.monthlyCapUsdMicros = 10_000_000;
        s.savedUsage = "unread";
        change(s);
      });

    it("is told without an amount, and a reset can be closed", async () => {
      invokeMock.mockResolvedValue(undefined);
      render(<Bound />);
      show(capped());
      const note = screen.getByText(/monthly spending limit only counts since Anyvox started/);
      expect(note.textContent).not.toMatch(/[$\d]/);
      show(capped((s) => void (s.savedUsage = "reset")));
      expect(screen.getByText(/monthly spending limit counts again from zero/)).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: i18n.t("common.dismiss") }));
      expect(calls("dismiss_usage_reset")).toEqual([undefined]);
      show(capped((s) => void (s.savedUsage = "read")));
      expect(screen.queryByText(/monthly spending limit/)).toBeNull();
    });

    it.each<[string, (s: Snapshot) => void]>([
      ["a free key", (s) => void (s.apiKeys.active = "free")],
      ["a cap that does not stop", (s) => void (s.settings.stopAtCap = false)],
      ["no cap", (s) => void (s.settings.monthlyCapUsdMicros = null)],
    ])("is not told with %s", (_name, change) => {
      render(<Bound />);
      show(capped(change));
      expect(screen.queryByText(/monthly spending limit/)).toBeNull();
    });
  });

  describe("composition", () => {
    it("chooses who a call translates, with no device in the window", () => {
      render(<Bound />);
      show(snapshot());
      expect(screen.getByRole("radiogroup", { name: "Who is translated?" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: /Microphone/ })).toBeNull();
      expect(screen.queryByRole("button", { name: /Headphones/ })).toBeNull();
      expect(screen.queryByRole("slider")).toBeNull();
    });

    it("has no scope in Listen mode", () => {
      render(<Bound />);
      show(listening());
      expect(screen.queryByRole("radiogroup", { name: "Who is translated?" })).toBeNull();
    });

    it("leaves the Speak output to the settings", () => {
      render(<Bound />);
      show(speaking());
      expect(screen.queryByRole("radiogroup", { name: "Output" })).toBeNull();
      expect(screen.queryByRole("switch")).toBeNull();
    });

    it("changes who is translated, even while translating", async () => {
      render(<Bound />);
      show(snapshot(live));
      await userEvent.click(screen.getByRole("radio", { name: "My voice" }));
      expect(calls("set_call_scope")).toEqual([{ scope: "mine" }]);
    });
  });

  describe("languages and output of one direction", () => {
    const labels = () =>
      [...document.querySelectorAll(".langs .field")].map((f) => [
        f.querySelector(".lbl")?.textContent,
        f.querySelector(".nom")?.textContent,
      ]);

    it("says which language is heard and which one is produced", async () => {
      render(<Bound />);
      show(listening());
      expect(labels()).toEqual([
        ["Original audio", "English"],
        ["Translate to", "French"],
      ]);
      show(speaking());
      expect(labels()).toEqual([
        ["I speak", "French"],
        ["Translate to", "English"],
      ]);
      await act(() => i18n.changeLanguage("fr"));
      expect(labels().map(([label]) => label)).toEqual(["Je parle", "Traduire en"]);
    });

    it("says in plain words what the languages chosen do", () => {
      render(<Bound />);
      show(listening());
      expect(screen.getByText("Audio in English is translated into French.")).toBeTruthy();
      show(speaking());
      expect(screen.getByText("Your voice in French is translated into English.")).toBeTruthy();
      show(listening((s) => void (s.settings.languages = null)));
      expect(document.querySelector(".langs-phrase")).toBeNull();
      show(snapshot());
      expect(document.querySelector(".langs-phrase")).toBeNull();
    });

    it("warns when the sound is already in my language, and swaps the languages", async () => {
      render(<Bound />);
      const untranslated = listening((s) => {
        s.translationEnabled = true;
        s.assembly = { voice: null, listen: { app: "player", voiceOver: true } };
        s.inbound.state = { name: "streaming", blockCause: null };
        s.inbound.untranslated = true;
      });
      show(untranslated);
      expect(screen.getByText("Nothing to translate: the audio seems to be in French already, or to have no voice.")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Swap: French → English" }));
      expect(calls("set_languages")).toEqual([{ languages: { mine: "en", theirs: "fr" } }]);

      await userEvent.click(screen.getByRole("button", { name: i18n.t("common.dismiss") }));
      expect(screen.queryByText(/Nothing to translate/)).toBeNull();
    });

    it("changes the same setting as before from the language heard", async () => {
      render(<Bound />);
      show(listening());
      await userEvent.click(screen.getByRole("button", { name: /^Original audio/ }));
      await userEvent.click(screen.getByRole("option", { name: /German/ }));
      expect(calls("set_languages")).toEqual([{ languages: { mine: "fr", theirs: "de" } }]);
    });

    it("names the output in use and leads to the audio settings", async () => {
      render(<Bound />);
      show(
        listening((s) => (s.devices.inUse.listenOutput = { id: "usb", name: "USB headset" })),
      );
      await userEvent.click(
        screen.getByRole("button", { name: "Output: Windows default · USB headset" }),
      );
      expect(useSettingsPage.getState().page).toBe("audio");
      show(speaking((s) => (s.settings.speakOutput = { kind: "file" })));
      expect(screen.getByRole("button", { name: "Output: File" })).toBeTruthy();
      show(speaking());
      expect(screen.getByRole("button", { name: "Output: No usable device" })).toBeTruthy();
    });

    it("leaves a call as it was", () => {
      render(<Bound />);
      show(snapshot());
      expect(labels().map(([label]) => label)).toEqual(["My language", "Other language"]);
      expect(screen.queryByRole("button", { name: /^Output/ })).toBeNull();
    });
  });

  describe("virtual cable", () => {
    it("says when the virtual cable is missing and leads to its set-up", async () => {
      invokeMock.mockImplementation((command: string) =>
        Promise.resolve(
          command === "cable_setup_status" ? { shipped: true, presence: "absent" } : undefined,
        ),
      );
      render(<Bound />);
      show(snapshot());
      expect(screen.getByText(/Virtual cable not found/)).toBeTruthy();
      expect(await screen.findByRole("button", { name: "Install VB-CABLE" })).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Audio settings" }));
      expect(useSettingsPage.getState().page).toBe("audio");
    });

    it("says nothing once the cable is ready, or when the call sends no voice", () => {
      render(<Bound />);
      show(
        snapshot((s) => {
          s.devices.virtualMic = { status: "ready", renderDevice: "cable-in", isDefaultMicrophone: false };
        }),
      );
      expect(screen.queryByText(/Virtual cable not found/)).toBeNull();
      show(snapshot((s) => (s.assembly = CALL_OTHER)));
      expect(screen.queryByText(/Virtual cable not found/)).toBeNull();
    });
  });

  describe("application asked at start", () => {
    const pick = () => screen.getByRole("dialog", { name: "Which app to translate?" });
    const launchButton = () =>
      within(pick()).getByRole("button", { name: "Start" }) as HTMLButtonElement;

    it("asks which app to listen to, then starts with it", async () => {
      render(<Bound />);
      show(listening());
      expect(screen.getByText("You'll choose the app when you start")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      const names = within(pick())
        .getAllByRole("radio")
        .map((r) => r.textContent);
      expect(names).toEqual(["Web browser", "Video player"]);
      expect(launchButton().disabled).toBe(true);
      await userEvent.click(within(pick()).getByRole("radio", { name: "Video player" }));
      await userEvent.click(launchButton());
      await waitFor(() => expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]));
      expect(calls("select_listen_app")).toEqual([{ id: "player" }]);
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("offers the last app chosen while it still runs", async () => {
      render(<Bound />);
      show(listening((s) => (s.settings.listenApp = "player")));
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(
        within(pick()).getByRole("radio", { name: "Video player" }).getAttribute("aria-checked"),
      ).toBe("true");
      expect(launchButton().disabled).toBe(false);
    });

    it("offers the last app chosen while it plays no sound, ticked", async () => {
      render(<Bound />);
      show(listening((s) => (s.settings.listenApp = "c:\\apps\\podcast.exe")));
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      const silent = within(pick()).getAllByRole("radio")[0]!;
      expect(silent.textContent).toBe("podcastSilent for now");
      expect(silent.getAttribute("aria-checked")).toBe("true");
      expect(launchButton().disabled).toBe(false);
      await userEvent.click(launchButton());
      await waitFor(() => expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]));
      expect(calls("select_listen_app")).toEqual([{ id: "c:\\apps\\podcast.exe" }]);
    });

    it("warns that a browser is turned down whole", async () => {
      render(<Bound />);
      show(listening());
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(screen.queryByText("The whole browser will be turned down.")).toBeNull();
      await userEvent.click(within(pick()).getByRole("radio", { name: "Web browser" }));
      expect(screen.getByText("The whole browser will be turned down.")).toBeTruthy();
    });

    it("says when no app plays sound", async () => {
      render(<Bound />);
      show(listening((s) => (s.devices.apps = [])));
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(within(pick()).getByText(/Play your video or podcast/)).toBeTruthy();
      expect(launchButton().disabled).toBe(true);
    });

    it("starts nothing when cancelled", async () => {
      render(<Bound />);
      show(listening());
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      await userEvent.click(within(pick()).getByRole("button", { name: "Cancel" }));
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(calls("set_translation_enabled")).toEqual([]);
      expect(calls("select_listen_app")).toEqual([]);
    });

    it("chooses the call app when a call translates the other person", async () => {
      render(<Bound />);
      show(snapshot((s) => (s.devices.apps = [PLAYER])));
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      await userEvent.click(within(pick()).getByRole("radio", { name: "Video player" }));
      await userEvent.click(launchButton());
      await waitFor(() => expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]));
      expect(calls("select_call_app")).toEqual([{ id: "player" }]);
    });

    it("starts my voice alone without the call app when a call translates both", async () => {
      render(<Bound />);
      show(
        snapshot((s) => {
          s.settings.callScope = "both";
          s.settings.callApp = "player";
          s.devices.apps = [PLAYER];
        }),
      );
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      await userEvent.click(within(pick()).getByRole("button", { name: "Start without the app" }));
      await waitFor(() => expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]));
      expect(calls("select_call_app")).toEqual([{ id: null }]);
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("offers no start without the app when only the other person is translated", async () => {
      render(<Bound />);
      show(
        snapshot((s) => {
          s.settings.callScope = "other";
          s.assembly = CALL_OTHER;
          s.devices.apps = [PLAYER];
        }),
      );
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(within(pick()).queryByRole("button", { name: "Start without the app" })).toBeNull();
    });

    it("starts at once when only my voice is translated", async () => {
      render(<Bound />);
      show(snapshot((s) => (s.assembly = CALL_MINE)));
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]);
    });

    it("drops the question once translation starts elsewhere", async () => {
      render(<Bound />);
      show(listening());
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(pick()).toBeTruthy();
      show(listening((s) => (s.translationEnabled = true)));
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("tells when Windows cannot capture one application", () => {
      render(<Bound />);
      show(listening((s) => (s.devices.appCaptureSupported = false)));
      expect(screen.getByText(/Windows 11 is needed/)).toBeTruthy();
      expect(
        (screen.getByRole("button", { name: "Start translating" }) as HTMLButtonElement).disabled,
      ).toBe(true);
    });
  });

  describe("start and stop", () => {
    it("starts and stops translation", async () => {
      render(<Bound />);
      show(
        snapshot((s) => {
          s.assembly = CALL_MINE;
          s.devices.virtualMic = { status: "ready", renderDevice: "cable-in", isDefaultMicrophone: false };
        }),
      );
      expect(screen.getByText("Ready")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]);
      show(snapshot(live));
      expect(screen.getByRole("timer").textContent).toBe("12:34");
      expect(screen.getByText("I speak")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Stop translating" }));
      expect(calls("set_translation_enabled")).toEqual([{ enabled: true }, { enabled: false }]);
    });

    it("says ready neither without the cable nor after a device error", () => {
      render(<Bound />);
      show(snapshot((s) => (s.assembly = CALL_MINE)));
      expect(screen.queryByText("Ready")).toBeNull();
      const cable = snapshot((s) => {
        s.assembly = CALL_MINE;
        s.devices.virtualMic = { status: "ready", renderDevice: "cable-in", isDefaultMicrophone: false };
      });
      show(cable, "device_not_found");
      expect(screen.queryByText("Ready")).toBeNull();
      // An error that does not hold the next start back changes nothing.
      show(cable, "idle_stopped");
      expect(screen.getByText("Ready")).toBeTruthy();
    });

    it("shows the I listen lane once the call app is chosen", () => {
      render(<Bound />);
      show(snapshot(live));
      expect(screen.queryByText("I listen")).toBeNull();
      expect(screen.getByText(/Without the call app, only your voice/)).toBeTruthy();
      show(
        snapshot((s) => {
          live(s);
          s.assembly.listen = { app: "app-1", voiceOver: true };
        }),
      );
      expect(screen.getByText("I listen")).toBeTruthy();
    });

    it("does not announce a translation while trying the voice", () => {
      render(<Bound />);
      show(snapshot((s) => (s.mode = "tryVoice")));
      expect(screen.getByRole("main").getAttribute("aria-label")).toBe(
        "Trying your voice, in the settings",
      );
    });
  });

  describe("errors", () => {
    it("explains an impossible translation and leads to the fix", async () => {
      render(<Bound />);
      show(snapshot((s) => (s.apiKeyPresent = false)));
      expect(screen.getByRole("alert").textContent).toContain("No key saved");
      await userEvent.click(screen.getByRole("button", { name: "Add my key" }));
      expect(useSettingsPage.getState().page).toBe("key");
    });

    it("tries again on demand, without a second message for the same error", async () => {
      render(<Bound />);
      show(
        snapshot((s) => {
          s.translationEnabled = true;
          s.outbound.state = { name: "backoff", blockCause: null };
          s.outbound.connection = { quality: "unavailable", cause: "no_internet" };
        }),
        "network",
      );
      expect(screen.getAllByRole("alert")).toHaveLength(1);
      await userEvent.click(screen.getByRole("button", { name: "Try again" }));
      await waitFor(() =>
        expect(calls("set_translation_enabled")).toEqual([{ enabled: false }, { enabled: true }]),
      );
    });

    it("translates command errors, in French too", async () => {
      render(<Bound />);
      show(snapshot(), "device_lost");
      expect(screen.getByText(/An audio device was disconnected/)).toBeTruthy();
      await act(() => i18n.changeLanguage("fr"));
      expect(screen.getByText(/Un périphérique audio a été débranché/)).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Masquer" }));
      expect(useEngine.getState().lastError).toBeNull();
    });
  });

  describe("languages", () => {
    it("asks before changing a language while translating", async () => {
      render(<Bound />);
      show(snapshot(live));
      await userEvent.click(screen.getByRole("button", { name: "Swap languages" }));
      const ask = screen.getByRole("alertdialog");
      expect(ask.textContent).toContain("Switch to");
      expect(calls("set_languages")).toEqual([]);
      expect(document.activeElement?.textContent).toBe("Cancel");
      await userEvent.click(within(ask).getByRole("button", { name: "Confirm" }));
      expect(calls("set_languages")).toEqual([{ languages: { mine: "en", theirs: "fr" } }]);
    });

    it("cancels a change while translating, the focus back on the button", async () => {
      render(<Bound />);
      show(snapshot(live));
      const swap = screen.getByRole("button", { name: "Swap languages" });
      await userEvent.click(swap);
      await userEvent.keyboard("{Escape}");
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(calls("set_languages")).toEqual([]);
      expect(document.activeElement).toBe(swap);
    });

    it("saves a favorite at once, and takes it back when refused", async () => {
      invokeMock.mockImplementation((command: string) =>
        command === "set_favorite_languages" ? Promise.reject("settings_unavailable") : Promise.resolve(),
      );
      render(<Bound />);
      show(snapshot((s) => (s.settings.favoriteLanguages = ["ja"])));
      await userEvent.click(screen.getByRole("button", { name: /My language/ }));
      expect(screen.getByRole("group", { name: "Favorites" })).toBeTruthy();
      const line = screen.getAllByRole("option", { name: "Japanese, favorite" })[0]!;
      const star = line.querySelector<HTMLButtonElement>("button.star")!;
      await userEvent.click(star);
      expect(calls("set_favorite_languages")).toEqual([{ codes: [] }]);
      await screen.findByText("Settings cannot be read or saved.");
      expect(screen.getByRole("group", { name: "Favorites" })).toBeTruthy();
    });

    it("refuses a favorite past the most kept, with its own message", async () => {
      const full = Array.from({ length: 50 }, (_, i) => `x${i}`);
      render(<Bound />);
      show(snapshot((s) => (s.settings.favoriteLanguages = full)));
      await userEvent.click(screen.getByRole("button", { name: /My language/ }));
      const german = screen.getAllByRole("option", { name: /German/ })[0]!;
      await userEvent.click(german.querySelector<HTMLButtonElement>("button.star")!);
      expect(calls("set_favorite_languages")).toEqual([]);
      expect(
        screen.getByText("Too many favorite languages: remove one before adding another."),
      ).toBeTruthy();
    });

    it("changes at once when not translating", async () => {
      render(<Bound />);
      show(snapshot());
      await userEvent.click(screen.getByRole("button", { name: "Swap languages" }));
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(calls("set_languages")).toEqual([{ languages: { mine: "en", theirs: "fr" } }]);
    });
  });

  describe("speak", () => {
    it("asks before starting again over a recording not saved", async () => {
      render(<Bound />);
      show(
        speaking((s) => {
          s.settings.speakOutput = { kind: "file" };
          s.recording = { state: "ready", durationMs: 65_000, saving: false };
        }),
      );
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      const dialog = screen.getByRole("dialog");
      expect(calls("set_translation_enabled")).toEqual([]);
      expect(document.activeElement).toBe(within(dialog).getByRole("button", { name: "Keep it" }));
      await userEvent.click(within(dialog).getByRole("button", { name: "Delete and start" }));
      await waitFor(() => expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]));
      expect(calls("discard_recording")).toEqual([undefined]);
    });

    it("holds Start back while the recording is being saved", () => {
      render(<Bound />);
      show(
        speaking((s) => {
          s.settings.speakOutput = { kind: "file" };
          s.recording = { state: "ready", durationMs: 65_000, saving: true };
        }),
      );
      const start = screen.getByRole("button", { name: "Start translating" });
      expect((start as HTMLButtonElement).disabled).toBe(true);
    });
  });
});

describe("ModeTabs", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  const selected = (name: string) =>
    screen.getByRole("tab", { name }).getAttribute("aria-selected");

  it("switches between Call, Listen and Speak", async () => {
    render(<Bound />);
    show(snapshot());
    expect(selected("Call")).toBe("true");
    await userEvent.click(screen.getByRole("tab", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([{ mode: "speak" }]);
    show(speaking());
    expect(selected("Speak")).toBe("true");
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    expect(calls("set_mode")).toEqual([{ mode: "speak" }, { mode: "listen" }]);
  });

  it("only looks at another tab while translating, Start greyed", async () => {
    render(<Bound />);
    show(snapshot(live));
    await userEvent.click(screen.getByRole("tab", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([]);
    expect(calls("set_translation_enabled")).toEqual([]);
    expect(selected("Speak")).toBe("true");
    expect(screen.getByText("Translation already running in the Call tab")).toBeTruthy();
    const start = screen.getByRole("button", { name: "Start translating" });
    expect((start as HTMLButtonElement).disabled).toBe(true);
    // Back to the running tab: its controls again.
    await userEvent.click(screen.getByRole("tab", { name: "Call" }));
    expect(screen.queryByText("Translation already running in the Call tab")).toBeNull();
    expect(calls("set_mode")).toEqual([]);
  });

  it("follows the tab on screen once translation stops", async () => {
    render(<Bound />);
    show(snapshot(live));
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    show(snapshot());
    await waitFor(() => expect(calls("set_mode")).toEqual([{ mode: "listen" }]));
    show(listening());
    expect(selected("Listen")).toBe("true");
  });

  it("stays on the running mode when its stop leaves an error or a recording", async () => {
    render(<Bound />);
    show(speaking(live));
    await userEvent.click(screen.getByRole("tab", { name: "Call" }));
    show(speaking((s) => (s.recording = { state: "ready", durationMs: 5_000, saving: false })));
    expect(selected("Speak")).toBe("true");
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    expect(calls("set_mode")).toEqual([{ mode: "listen" }]);

    show(snapshot(live));
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    show(snapshot(), "network");
    expect(selected("Call")).toBe("true");
  });

  it("lets a mode changed elsewhere win over the tab looked at", async () => {
    render(<Bound />);
    show(snapshot(live));
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    show(speaking());
    expect(selected("Speak")).toBe("true");
    expect(calls("set_mode")).toEqual([]);
  });
});
