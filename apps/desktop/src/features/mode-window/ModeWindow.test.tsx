import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { App, Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { CALL_MINE, CALL_OTHER, LISTEN_ONLY, VOICE } from "../../test/assembly";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { ModeTabs } from "../mode-tabs/ModeTabs";
import { ModeWindow } from "./ModeWindow";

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

const panel = (name: string) => screen.getByRole("region", { name });

describe("ModeWindow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  describe("composition", () => {
    it("shows both panels for a call translating both voices", () => {
      render(<Bound />);
      show(snapshot());
      expect(panel("My voice")).toBeTruthy();
      expect(panel("The other person")).toBeTruthy();
      expect(screen.getByRole("radiogroup", { name: "Who is translated?" })).toBeTruthy();
    });

    it("follows the assembly of the call scope", () => {
      render(<Bound />);
      show(snapshot((s) => (s.assembly = CALL_MINE)));
      expect(panel("My voice")).toBeTruthy();
      expect(screen.queryByRole("region", { name: "The other person" })).toBeNull();
      show(snapshot((s) => (s.assembly = CALL_OTHER)));
      expect(screen.queryByRole("region", { name: "My voice" })).toBeNull();
      expect(panel("The other person")).toBeTruthy();
    });

    it("shows only the listening panel in Listen mode, without the scope", () => {
      render(<Bound />);
      show(listening());
      expect(panel("What you listen to")).toBeTruthy();
      expect(screen.queryByRole("region", { name: "My voice" })).toBeNull();
      expect(screen.queryByRole("radiogroup", { name: "Who is translated?" })).toBeNull();
    });

    it("shows the voice panel with the output choice in Speak mode", () => {
      render(<Bound />);
      show(speaking());
      expect(within(panel("My voice")).getByRole("radiogroup", { name: "Output" })).toBeTruthy();
      expect(screen.queryByRole("region", { name: "What you listen to" })).toBeNull();
    });

    it("changes who is translated, even while translating", async () => {
      render(<Bound />);
      show(snapshot(live));
      await userEvent.click(screen.getByRole("radio", { name: "My voice" }));
      expect(calls("set_call_scope")).toEqual([{ scope: "mine" }]);
    });
  });

  describe("devices", () => {
    it("names the devices, Windows' by default, and the one in use", async () => {
      render(<Bound />);
      show(
        snapshot((s) => {
          s.devices.capture = [
            { id: "rt", name: "Realtek mic", flow: "capture", kind: "physical", isDefault: true },
            { id: "usb", name: "USB mic", flow: "capture", kind: "physical", isDefault: false },
          ];
          s.devices.virtualMic = {
            status: "ready",
            renderDevice: "cable-in",
            isDefaultMicrophone: false,
          };
          s.devices.render = [
            { id: "cable-in", name: "CABLE Input", flow: "render", kind: "virtual", isDefault: false },
          ];
        }),
      );
      const voice = panel("My voice");
      expect(within(voice).getByRole("button", { name: /Microphone/ }).textContent).toBe(
        "Windows default · Realtek mic",
      );
      expect(within(voice).getByText("CABLE Input (virtual cable)")).toBeTruthy();
      await userEvent.click(within(voice).getByRole("button", { name: /Microphone/ }));
      await userEvent.click(screen.getByRole("option", { name: "USB mic" }));
      expect(calls("select_microphone")).toEqual([{ id: "usb" }]);

      show(
        snapshot((s) => {
          live(s);
          s.settings.microphone = "usb";
          s.devices.inUse.microphone = { id: "rt", name: "Realtek mic" };
        }),
      );
      expect(screen.getByText("In use: Realtek mic")).toBeTruthy();
    });

    it("says when the virtual cable is missing and leads to its set-up", async () => {
      render(<Bound />);
      show(snapshot());
      expect(screen.getByText(/The virtual cable is not installed/)).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Set it up" }));
      expect(calls("open_settings_window")).toEqual([{ section: "audio" }]);
    });

    it("keeps the devices changeable while translating", () => {
      render(<Bound />);
      show(snapshot(live));
      expect(
        (screen.getByRole("button", { name: /Microphone/ }) as HTMLButtonElement).disabled,
      ).toBe(false);
      expect(
        (screen.getByRole("button", { name: /Headphones/ }) as HTMLButtonElement).disabled,
      ).toBe(false);
    });
  });

  describe("applications", () => {
    it("chooses the listened application in a list", async () => {
      render(<Bound />);
      show(listening());
      expect(screen.getByText("Choose an app first")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Change: Listened app" }));
      const dialog = screen.getByRole("dialog", { name: "Which app to translate?" });
      const names = within(dialog)
        .getAllByRole("radio")
        .map((r) => r.textContent);
      expect(names).toEqual(["No app", "Web browser", "Video player"]);
      await userEvent.click(within(dialog).getByRole("radio", { name: "Video player" }));
      expect(calls("select_listen_app")).toEqual([{ id: "player" }]);
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("chooses the call application in a call", async () => {
      render(<Bound />);
      show(snapshot((s) => (s.devices.apps = [PLAYER])));
      await userEvent.click(screen.getByRole("button", { name: "Change: Call app" }));
      await userEvent.click(screen.getByRole("radio", { name: "Video player" }));
      expect(calls("select_call_app")).toEqual([{ id: "player" }]);
    });

    it("locks the application while translating", () => {
      render(<Bound />);
      show(
        listening((s) => {
          s.settings.listenApp = "player";
          s.assembly = { voice: null, listen: { app: "player", voiceOver: true } };
          s.translationEnabled = true;
          s.inbound.state = { name: "streaming", blockCause: null };
        }),
      );
      const change = screen.getByRole("button", { name: "Change: Listened app" });
      expect((change as HTMLButtonElement).disabled).toBe(true);
      expect(screen.getByText("Stop to change")).toBeTruthy();
      expect(screen.getByRole("group", { name: "Translation activity" })).toBeTruthy();
    });

    it("keeps the application locked while on, even when the session cannot run", () => {
      render(<Bound />);
      show(
        listening((s) => {
          s.settings.listenApp = "player";
          s.assembly = { voice: null, listen: { app: "player", voiceOver: true } };
          s.translationEnabled = true;
          s.inbound.state = { name: "blocked", blockCause: "keyRejected" };
        }),
      );
      const change = screen.getByRole("button", { name: "Change: Listened app" });
      expect((change as HTMLButtonElement).disabled).toBe(true);
    });

    it("warns that a browser is turned down whole, before starting only", () => {
      render(<Bound />);
      show(listening((s) => (s.settings.listenApp = "web")));
      expect(screen.getByText("The whole browser will be turned down.")).toBeTruthy();
    });

    it("tells when Windows cannot capture one application", () => {
      render(<Bound />);
      show(listening((s) => (s.devices.appCaptureSupported = false)));
      expect(screen.getByText(/listen mode needs Windows 11/)).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Change: Listened app" })).toBeNull();
    });

    it("shows the volume of the original, 5 % at least", () => {
      render(<Bound />);
      show(listening((s) => (s.settings.originalVolume = 40)));
      const slider = screen.getByRole("slider", { name: "Original volume during the translation" });
      expect(slider.getAttribute("min")).toBe("5");
      expect((slider as HTMLInputElement).value).toBe("40");
    });
  });

  describe("start and stop", () => {
    it("starts and stops translation", async () => {
      render(<Bound />);
      show(snapshot());
      expect(screen.getByText("Ready")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
      expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]);
      show(snapshot(live));
      expect(screen.getByRole("timer").textContent).toBe("12:34");
      expect(screen.getByText("I speak")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Stop translating" }));
      expect(calls("set_translation_enabled")).toEqual([{ enabled: true }, { enabled: false }]);
    });

    it("shows the I listen lane once the call app is chosen", () => {
      render(<Bound />);
      show(snapshot(live));
      expect(screen.queryByText("I listen")).toBeNull();
      expect(screen.getByText(/once you choose the call app/)).toBeTruthy();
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
      expect(calls("open_settings_window")).toEqual([{ section: "key" }]);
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
      expect(screen.getByText("An audio device was disconnected.")).toBeTruthy();
      await act(() => i18n.changeLanguage("fr"));
      expect(screen.getByText("Un périphérique audio a été débranché.")).toBeTruthy();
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

    it("changes at once when not translating", async () => {
      render(<Bound />);
      show(snapshot());
      await userEvent.click(screen.getByRole("button", { name: "Swap languages" }));
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(calls("set_languages")).toEqual([{ languages: { mine: "en", theirs: "fr" } }]);
    });
  });

  describe("speak", () => {
    it("locks the output and the playback while translating", () => {
      render(<Bound />);
      show(
        speaking((s) => {
          s.translationEnabled = true;
          s.outbound.state = { name: "streaming", blockCause: null };
        }),
      );
      const output = screen.getByRole("radiogroup", { name: "Output" });
      for (const r of within(output).getAllByRole("radio")) {
        expect((r as HTMLButtonElement).disabled).toBe(true);
      }
      expect(screen.getAllByText(/cannot change while translating/).length).toBeGreaterThan(0);
      // The headphones switch stays changeable.
      expect(
        (screen.getByRole("switch", { name: "I'm listening with headphones" }) as HTMLButtonElement)
          .disabled,
      ).toBeFalsy();
    });

    it("chooses a file, the cable only once installed", async () => {
      render(<Bound />);
      show(speaking());
      const output = screen.getByRole("radiogroup", { name: "Output" });
      expect((within(output).getByRole("radio", { name: "Cable" }) as HTMLButtonElement).disabled).toBe(
        true,
      );
      await userEvent.click(within(output).getByRole("radio", { name: "File" }));
      expect(calls("set_speak_output")).toEqual([{ output: { kind: "file" } }]);
    });

    it("turns 'I'm listening with headphones' on: the echo guard off", async () => {
      render(<Bound />);
      show(speaking());
      const sw = screen.getByRole("switch", { name: "I'm listening with headphones" });
      expect(sw.getAttribute("aria-checked")).toBe("false");
      await userEvent.click(sw);
      expect(calls("set_speak_echo_guard")).toEqual([{ enabled: false }]);
    });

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

  it("switches between Call, Listen and Speak", async () => {
    render(<ModeTabs />);
    show(snapshot());
    expect(screen.getByRole("tab", { name: "Call" }).getAttribute("aria-selected")).toBe("true");
    await userEvent.click(screen.getByRole("tab", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([{ mode: "speak" }]);
    show(snapshot((s) => (s.mode = "speak")));
    expect(screen.getByRole("tab", { name: "Speak" }).getAttribute("aria-selected")).toBe("true");
    await userEvent.click(screen.getByRole("tab", { name: "Listen" }));
    expect(calls("set_mode")).toEqual([{ mode: "speak" }, { mode: "listen" }]);
  });
});

