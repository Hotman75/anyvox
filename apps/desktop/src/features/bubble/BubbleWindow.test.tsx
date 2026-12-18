import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { BubbleWindow } from "./BubbleWindow";

const show = (s: Snapshot) => act(() => useEngine.setState({ snapshot: s, lastError: null }));

/** The state block, which holds the hover. */
const state = () => document.querySelector<HTMLElement>(".etat-b")!;

/** Only the own voice is translated: no application to choose. */
const mine = (s: Snapshot) => {
  s.settings.callScope = "mine";
  s.assembly.listen = null;
};

const live = (s: Snapshot) => {
  mine(s);
  s.translationEnabled = true;
  s.translationElapsedMs = 754_000;
  s.outbound.state = { name: "streaming", blockCause: null };
  s.outbound.output = "translation";
};

describe("BubbleWindow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("starts translation and goes back to the main window", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    expect(screen.getByRole("toolbar", { name: "Anyvox floating bubble" })).toBeTruthy();
    expect(document.documentElement.classList.contains("view-bubble")).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: "Start translating" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: true }]);
    await userEvent.click(screen.getByRole("button", { name: "Back to the main window" }));
    expect(calls("show_main_window")).toEqual([undefined]);
  });

  it("moves between its buttons with the arrows, Home and End", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const buttons = within(screen.getByRole("toolbar"))
      .getAllByRole<HTMLButtonElement>("button")
      .filter((b) => !b.disabled);
    act(() => buttons[0]!.focus());
    await userEvent.keyboard("{ArrowRight}");
    expect(document.activeElement).toBe(buttons[1]);
    await userEvent.keyboard("{End}");
    expect(document.activeElement).toBe(buttons.at(-1));
    await userEvent.keyboard("{Home}");
    expect(document.activeElement).toBe(buttons[0]);
  });

  it("shows only the red dot and the timer while translating", async () => {
    render(<BubbleWindow />);
    show(snapshot(live));
    expect(screen.getByRole("img", { name: "Translating" })).toBeTruthy();
    expect(screen.queryByText("Translating")).toBeNull();
    expect(screen.getByRole("timer").textContent).toBe("12:34");
    expect(screen.getByRole("img", { name: "Voice activity" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Stop translating" }));
    expect(calls("set_translation_enabled")).toEqual([{ enabled: false }]);
  });

  it("opens the main window when translation cannot start", async () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.apiKeyPresent = false)));
    // "Unavailable", then the cause and what to do (read out, shown on hover).
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toBe(
      "UnavailableNo key saved. Add your Gemini key in the settings: Google gives it for free.",
    );
    expect(state().title).toBe(
      "Unavailable · No key saved. Add your Gemini key in the settings: Google gives it for free.",
    );
    expect(screen.queryByRole("button", { name: "Start translating" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Open the main window to see why" }));
    expect(calls("show_main_window")).toEqual([undefined]);
  });

  it("opens the main window while the first use is not finished", async () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.settings.onboardingDone = false)));
    expect(screen.queryByRole("button", { name: "Start translating" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Open the main window to see why" }));
    expect(calls("show_main_window")).toEqual([undefined]);
  });

  it("keeps the focus on the main button when it starts to open the main window", () => {
    render(<BubbleWindow />);
    show(snapshot(live));
    const main = screen.getByRole("button", { name: "Stop translating" });
    act(() => main.focus());
    show(snapshot((s) => void (s.apiKeyPresent = false)));
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Open the main window to see why" }),
    );
  });

  it("says why it stopped by itself, instead of ready", () => {
    render(<BubbleWindow />);
    show(snapshot(mine));
    expect(screen.getByText("Ready")).toBeTruthy();
    act(() => useEngine.setState({ lastError: "idle_stopped" }));
    expect(screen.queryByText("Ready")).toBeNull();
    expect(screen.getByText("Stopped: 10 min without speech")).toBeTruthy();
    expect(screen.getByTitle(/Press to resume translating$/)).toBeTruthy();
  });

  it("changes mode and, in a call, who is translated", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const modes = screen.getByRole("group", { name: "Mode" });
    expect(within(modes).getByRole("button", { name: "Call" }).getAttribute("aria-pressed")).toBe(
      "true",
    );
    await userEvent.click(within(modes).getByRole("button", { name: "Speak" }));
    expect(calls("set_mode")).toEqual([{ mode: "speak" }]);
    const scope = screen.getByRole("group", { name: "Who is translated?" });
    expect(within(scope).getByRole("button", { name: "Both" }).getAttribute("aria-pressed")).toBe(
      "true",
    );
    await userEvent.click(within(scope).getByRole("button", { name: "My voice" }));
    expect(calls("set_call_scope")).toEqual([{ scope: "mine" }]);
  });

  it("writes who is translated in words, changeable while translating", async () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.translationEnabled = true)));
    const texts = () =>
      within(screen.getByRole("group", { name: i18n.t("scope.label") }))
        .getAllByRole("button")
        .map((b) => b.textContent);
    expect(texts()).toEqual(["Both", "My voice", "The other"]);
    const other = screen.getByRole("button", { name: "The other" });
    expect(other.getAttribute("title")).toBe(
      "The other · Only the other person's voice is translated, for you",
    );
    await userEvent.click(other);
    expect(calls("set_call_scope")).toEqual([{ scope: "other" }]);
    await act(() => i18n.changeLanguage("fr"));
    expect(texts()).toEqual(["Les deux", "Ma voix", "L'autre"]);
  });

  it("locks the other modes while translating, saying why", async () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        s.translationEnabled = true;
      }),
    );
    const modes = screen.getByRole("group", { name: "Mode" });
    const speak = within(modes).getByRole("button", { name: "Speak" });
    expect(speak.getAttribute("aria-disabled")).toBe("true");
    expect(speak.getAttribute("title")).toBe("Speak · Stop the translation to change mode");
    await userEvent.click(speak);
    expect(calls("set_mode")).toEqual([]);
    expect(within(modes).getByRole("button", { name: "Call" }).getAttribute("aria-disabled")).toBeNull();
  });

  it("shows the scope only in a call, and only my voice without app capture", () => {
    render(<BubbleWindow />);
    show(snapshot((s) => void (s.devices.appCaptureSupported = false)));
    const scope = screen.getByRole("group", { name: "Who is translated?" });
    expect((within(scope).getByRole("button", { name: "Both" }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    expect(
      (within(scope).getByRole("button", { name: "My voice" }) as HTMLButtonElement).disabled,
    ).toBe(false);
    show(
      snapshot((s) => {
        s.mode = "listen";
        s.assembly = { voice: null, listen: { app: null, voiceOver: true } };
      }),
    );
    expect(screen.queryByRole("group", { name: "Who is translated?" })).toBeNull();
  });

  it("sends to the main window when an app or a saved recording is missing", async () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        s.mode = "listen";
        s.assembly = { voice: null, listen: { app: null, voiceOver: true } };
      }),
    );
    expect(screen.getByRole("status").textContent).toBe("Choose an app");
    show(
      snapshot((s) => {
        s.mode = "speak";
        s.assembly.listen = null;
        s.settings.speakOutput = { kind: "file" };
        s.recording = { state: "ready", durationMs: 4000, saving: false };
      }),
    );
    expect(state().title).toContain("A recording waits in the main window");
    expect(screen.queryByRole("button", { name: "Start translating" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Open the main window to see why" }));
    expect(calls("show_main_window")).toEqual([undefined]);
  });

  it("goes back to the main window each time a recording is pending", async () => {
    render(<BubbleWindow />);
    show(snapshot());
    const before = calls("show_main_window").length;
    for (let i = 1; i <= 2; i++) {
      act(() => useEngine.getState().setError("recording_pending"));
      await waitFor(() => expect(calls("show_main_window").length).toBe(before + i));
      expect(useEngine.getState().lastError).toBeNull();
    }
  });

  it("stays live on a weak connection", () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        live(s);
        s.outbound.connection = { quality: "weak", cause: null };
      }),
    );
    expect(screen.getByRole("status").textContent).toMatch(/^Running late./);
    expect(screen.getByRole("button", { name: "Stop translating" })).toBeTruthy();
  });

  it("keeps the timer beside a warning, told on hover", () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        live(s);
        s.settings.callScope = "both";
        s.assembly.listen = { app: null, voiceOver: true };
      }),
    );
    expect(screen.getByRole("status").textContent).toContain("Choose an app · Without the call app");
    expect(state().title).toContain("Choose an app · Without the call app");
    expect(screen.getByRole("timer").textContent).toBe("12:34");
    expect(screen.getByRole("toolbar").className).toContain("faible");
  });

  it("tells a device that fails, with the way to stop", () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        live(s);
        s.outbound.lastError = "device_lost";
      }),
    );
    expect(screen.getByRole("alert").textContent).toContain("Audio problem");
    expect(state().title).toContain(i18n.t("errors.device_lost"));
    expect(screen.getByRole("toolbar").className).toContain("erreur");
    expect(screen.getByRole("button", { name: "Stop translating" })).toBeTruthy();
  });

  it("tells a passing error for a while only", () => {
    vi.useFakeTimers();
    try {
      render(<BubbleWindow />);
      show(snapshot(mine));
      act(() => useEngine.getState().setError("internal"));
      expect(screen.getByText("Check this")).toBeTruthy();
      act(() => void vi.advanceTimersByTime(30_000));
      expect(screen.getByText("Ready")).toBeTruthy();
      expect(useEngine.getState().lastError).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps telling that the spending limit stopped it", () => {
    vi.useFakeTimers();
    try {
      render(<BubbleWindow />);
      show(snapshot(mine));
      act(() => useEngine.getState().setError("budget_reached"));
      act(() => void vi.advanceTimersByTime(60_000));
      expect(state().title).toContain(i18n.t("errors.budget_reached"));
      // Pressing Start tells it anew: the button stays.
      expect(screen.getByRole("button", { name: "Start translating" })).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });

  it("tells the cause and what to do when translation is impossible", () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        live(s);
        s.outbound.connection = { quality: "unavailable", cause: "no_internet" };
      }),
    );
    const alert = screen.getByRole("alert");
    expect(state().title).toContain(
      "No Internet connection. Check your Wi-Fi or your cable, then try again.",
    );
    expect(alert.textContent).toContain("Unavailable");
    expect(screen.getByRole("toolbar").className).toContain("erreur");
    // The main window, one click away, shows the card with its button.
    expect(screen.getByRole("button", { name: "Back to the main window" })).toBeTruthy();
  });
});
