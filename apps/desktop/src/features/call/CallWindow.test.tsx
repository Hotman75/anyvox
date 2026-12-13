import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { CallWindow } from "./CallWindow";

const show = (s: Snapshot, lastError: string | null = null) =>
  act(() => useEngine.setState({ snapshot: s, lastError }));

describe("CallWindow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("starts and stops translation with the big button", async () => {
    render(<CallWindow />);
    show(snapshot());
    expect(screen.getByText("Ready")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]);

    show(
      snapshot((s) => {
        s.translationEnabled = true;
        s.translationElapsedMs = 754_000;
        s.outbound.state = { name: "streaming", blockCause: null };
        s.outbound.output = "translation";
      }),
    );
    expect(screen.getByText("Translating")).toBeTruthy();
    expect(screen.getByRole("timer").textContent).toBe("12:34");
    await userEvent.click(screen.getByRole("button", { name: "Stop translating" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: true }, { enabled: false }]);
  });

  it("does not announce a translation while trying the voice", () => {
    render(<CallWindow />);
    show(
      snapshot((s) => {
        s.mode = "tryVoice";
        s.outbound.state = { name: "streaming", blockCause: null };
      }),
    );
    expect(screen.getByRole("main").getAttribute("aria-label")).toBe(
      "Trying your voice, in the settings",
    );
  });

  it("shows a weak connection and why it retries", () => {
    render(<CallWindow />);
    show(
      snapshot((s) => {
        s.translationEnabled = true;
        s.outbound.state = { name: "backoff", blockCause: null };
        s.outbound.output = "original";
        s.outbound.lastError = "network";
      }),
    );
    expect(screen.getByText("Weak connection")).toBeTruthy();
    expect(screen.getByText("No Internet connection: trying again")).toBeTruthy();
  });

  it("explains an impossible translation and leads to the fix", async () => {
    render(<CallWindow />);
    show(snapshot((s) => (s.apiKeyPresent = false)));
    expect(screen.getByRole("alert").textContent).toContain("No key saved");
    expect(
      (screen.getByRole("button", { name: "Start translating" }) as HTMLButtonElement).disabled,
    ).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: "Add my key" }));
    expect(calls("open_settings_window")).toEqual([{ section: "key" }]);
  });

  it("lets a blocked translation be stopped", async () => {
    render(<CallWindow />);
    show(
      snapshot((s) => {
        s.translationEnabled = true;
        s.outbound.state = { name: "blocked", blockCause: "quota" };
      }),
    );
    expect(screen.getByText("Your usage limit is reached")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Stop translating" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: false }]);
  });

  it("translates command errors, in French too", async () => {
    render(<CallWindow />);
    show(snapshot(), "device_lost");
    expect(screen.getByText("An audio device was disconnected.")).toBeTruthy();
    await act(() => i18n.changeLanguage("fr"));
    expect(screen.getByText("Un périphérique audio a été débranché.")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Masquer" }));
    expect(useEngine.getState().lastError).toBeNull();
  });

  it("allows the same language on both sides", () => {
    render(<CallWindow />);
    show(snapshot((s) => (s.settings.languages = { mine: "fr", theirs: "fr" })));
    expect(screen.getByText("Same language on both sides: whether your voice is transformed is still to be confirmed")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Swap languages" }) as HTMLButtonElement).disabled).toBe(
      true,
    );
  });

  it("warns of a weak connection reported by the engine, without stopping", () => {
    render(<CallWindow />);
    show(
      snapshot((s) => {
        s.translationEnabled = true;
        s.outbound.state = { name: "streaming", blockCause: null };
        s.outbound.output = "translation";
        s.inbound.connection = { quality: "weak", cause: null };
      }),
    );
    expect(screen.getByText("Weak connection")).toBeTruthy();
    expect(screen.getByText("The translation may fall behind")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Stop translating" })).toBeTruthy();
    expect(screen.getByRole("timer")).toBeTruthy();
  });

  it("tells why translation is impossible and tries again on demand", async () => {
    render(<CallWindow />);
    show(
      snapshot((s) => {
        s.translationEnabled = true;
        s.outbound.state = { name: "backoff", blockCause: null };
        s.outbound.connection = { quality: "unavailable", cause: "no_internet" };
      }),
      "network",
    );
    const card = screen.getByRole("alert");
    expect(card.textContent).toContain("No Internet connection");
    expect(card.textContent).toContain("Check your Wi-Fi or your cable, then try again.");
    // The card already says it: no second message for the same error.
    expect(screen.queryByText("The service cannot be reached.")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() =>
      expect(calls("set_translation_enabled")).toEqual([{ enabled: false }, { enabled: true }]),
    );
  });

  it("shows each unavailable cause of the engine with its sentence", () => {
    const cases: [string, string][] = [
      ["service_unreachable", "Google's service is not answering"],
      ["key_rejected", "Your key was refused"],
      ["quota", "Your usage limit is reached"],
      ["region_unsupported", "The translation service is not offered in your region"],
      ["language_unsupported", "This language is not supported"],
    ];
    for (const [cause, text] of cases) {
      const view = render(<CallWindow />);
      show(
        snapshot((s) => {
          s.translationEnabled = true;
          s.outbound.state = { name: "streaming", blockCause: null };
          s.inbound.connection = { quality: "unavailable", cause };
        }),
      );
      expect(screen.getByRole("alert").textContent).toContain(text);
      view.unmount();
    }
  });

  it("asks for the call application and leads to the audio settings", async () => {
    render(<CallWindow />);
    show(snapshot());
    expect(
      screen.getByText("The other person's voice is not translated: choose your call app."),
    ).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Choose the call app" }));
    expect(calls("open_settings_window")).toEqual([{ section: "audio" }]);
  });

  it("says when Windows cannot translate the other person's voice", () => {
    render(<CallWindow />);
    show(snapshot((s) => (s.devices.appCaptureSupported = false)));
    expect(
      screen.getByText(
        "Your Windows cannot translate the other person's voice (Windows 11 needed): only your voice is translated.",
      ),
    ).toBeTruthy();
  });

  it("says nothing about the other person when their voice is not to be translated", () => {
    render(<CallWindow />);
    show(snapshot((s) => (s.settings.inboundEnabled = false)));
    expect(screen.queryByRole("button", { name: "Choose the call app" })).toBeNull();
  });

  it("shows the I listen lane while translating the call application", () => {
    render(<CallWindow />);
    const live = (s: Snapshot) => {
      s.translationEnabled = true;
      s.outbound.state = { name: "streaming", blockCause: null };
      s.outbound.output = "translation";
    };
    show(snapshot(live));
    expect(screen.queryByText("I listen")).toBeNull();
    show(
      snapshot((s) => {
        live(s);
        s.settings.callApp = "app-1";
      }),
    );
    expect(screen.getByText("I speak")).toBeTruthy();
    expect(screen.getByText("I listen")).toBeTruthy();
    expect(screen.getByText("Translation: English to French")).toBeTruthy();
  });
});
