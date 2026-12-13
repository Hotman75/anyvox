import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { BubbleWindow } from "./BubbleWindow";

const show = (s: Snapshot) => act(() => useEngine.setState({ snapshot: s, lastError: null }));

const live = (s: Snapshot) => {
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
    expect(alert.getAttribute("title")).toBe(
      "No key saved. Add your Gemini key in the settings: Google gives it for free.",
    );
    expect(screen.queryByRole("button", { name: "Start translating" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Open the main window to see why" }));
    expect(calls("show_main_window")).toEqual([undefined]);
  });

  it("keeps only the Call mode usable", () => {
    render(<BubbleWindow />);
    show(snapshot());
    const call = screen.getByRole("button", { name: "Call" });
    expect(call.getAttribute("aria-pressed")).toBe("true");
    expect((screen.getByRole("button", { name: "Listen" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("stays live on a weak connection", () => {
    render(<BubbleWindow />);
    show(
      snapshot((s) => {
        live(s);
        s.outbound.connection = { quality: "weak", cause: null };
      }),
    );
    expect(screen.getByRole("status").textContent).toBe("Weak connection");
    expect(screen.getByRole("button", { name: "Stop translating" })).toBeTruthy();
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
    expect(alert.getAttribute("title")).toBe(
      "No Internet connection. Check your Wi-Fi or your cable, then try again.",
    );
    expect(alert.textContent).toContain("Unavailable");
    expect(screen.getByRole("toolbar").className).toContain("erreur");
    // The main window, one click away, shows the card with its button.
    expect(screen.getByRole("button", { name: "Back to the main window" })).toBeTruthy();
  });
});
