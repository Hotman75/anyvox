import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, type MockInstance, vi } from "vitest";
import i18n from "../../i18n";
import type { OnboardingEntry } from "../../ipc/onboarding";
import type { Snapshot } from "../../ipc/types";
import { EMBEDDED_CATALOG } from "../../lib/languageCatalog";
import { useEngine } from "../../state/engine";
import { useSettingsPage } from "../../state/settingsPage";
import { useLanguageCatalogStore } from "../../state/languageCatalog";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { MainWindow } from "../../MainWindow";

/** A first start: nothing chosen yet, walkthrough not done. */
const firstStart = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.settings.onboardingDone = false;
    s.settings.consentAccepted = false;
    s.settings.languages = null;
    change(s);
  });

/** Async: Rust is asked how to enter the walkthrough. */
const show = (s: Snapshot | null) =>
  act(async () => useEngine.setState({ snapshot: s, lastError: null }));

/** Rust's answers; the walkthrough starts from its first screen by default. */
const answers = (entry: OnboardingEntry, other: (command: string) => unknown = () => undefined) =>
  invokeMock.mockImplementation((command: string) =>
    command === "onboarding_entry" ? Promise.resolve(entry) : Promise.resolve(other(command)),
  );

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const heading = () => screen.getByRole("heading", { level: 2 });

/** Moves from the welcome screen to the connection step (languages kept). */
async function toConnection() {
  await userEvent.click(button("Get started"));
  await userEvent.click(button("Continue"));
  await screen.findByRole("heading", { level: 2, name: /Connect Anyvox|Before your first/ });
}

/** Leaves the step about several people, nothing turned on. */
async function pastPeople() {
  expect(heading().textContent).toBe("Several people?");
  expect(document.activeElement).toBe(heading());
  await userEvent.click(await screen.findByRole("button", { name: /^(Not now|Continue)$/ }));
}

let languages: MockInstance;

// jsdom lays nothing out: the language menu scrolls its active option.
Element.prototype.scrollIntoView = () => {};

describe("Onboarding", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    answers("replayed");
    languages = vi.spyOn(Navigator.prototype, "languages", "get").mockReturnValue(["en-US"]);
  });
  afterEach(async () => {
    languages.mockRestore();
    await show(null);
  });

  it("waits for the engine, then shows the walkthrough, then the call", async () => {
    render(<MainWindow />);
    // Neither screen before the engine answers.
    expect(screen.queryByText("Speak your language, they hear theirs")).toBeNull();
    expect(screen.queryByRole("button", { name: "Start translating" })).toBeNull();
    await show(firstStart());
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
      "Speak your language, they hear theirs",
    );
    await show(snapshot());
    expect(screen.queryByText("Speak your language, they hear theirs")).toBeNull();
    expect(button("Start translating")).toBeTruthy();
  });

  it("goes through the steps, back and forth, focusing each title", async () => {
    render(<MainWindow />);
    await show(firstStart((s) => (s.settings.languages = { mine: "fr", theirs: "en" })));
    expect(screen.queryByRole("list", { name: "Steps" })).toBeNull();

    await userEvent.click(button("Get started"));
    expect(heading().textContent).toBe("Your languages");
    expect(document.activeElement).toBe(heading());
    const current = screen
      .getByRole("list", { name: "Steps" })
      .querySelector("[aria-current=step]");
    expect(current?.textContent).toBe("1Languages");

    await userEvent.click(button("Continue"));
    // The pair did not change: nothing to save.
    expect(calls("set_languages")).toEqual([]);
    expect(heading().textContent).toBe("Before your first call");
    expect(document.activeElement).toBe(heading());
    expect(screen.getByText(/step done/)).toBeTruthy();

    await userEvent.click(button("Back"));
    expect(heading().textContent).toBe("Your languages");
    await userEvent.click(button("Back"));
    expect(screen.getByRole("heading", { level: 1 })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });

  it("suggests my language from Windows and saves the pair on Continue", async () => {
    languages.mockReturnValue(["de-DE", "en-US"]);
    render(<MainWindow />);
    await show(firstStart());
    await userEvent.click(button("Get started"));

    expect(button(/My language/).textContent).toContain("German");
    expect(button(/My language/).getAttribute("aria-describedby")).toBe("onb-mine-suggested");
    expect(screen.getByText("Suggested from your Windows")).toBeTruthy();
    // No language for the other person by default.
    expect(button(/Other language/).textContent).toContain("Choose");
    expect((button("Continue") as HTMLButtonElement).disabled).toBe(true);

    await userEvent.click(button(/Other language/));
    const english = screen
      .getAllByRole("option")
      .find((o) => o.querySelector("span")?.textContent === "English");
    if (!english) throw new Error("English is not offered");
    await userEvent.click(english);
    expect(button(/Other language/).textContent).toContain("English");

    await userEvent.click(button("Continue"));
    expect(calls("set_languages")).toEqual([{ languages: { mine: "de", theirs: "en" } }]);
    expect(heading().textContent).toBe("Before your first call");
  });

  it("never suggests the other person's language to be mine", async () => {
    languages.mockReturnValue(["fr-FR"]);
    render(<MainWindow />);
    await show(firstStart((s) => (s.settings.recentLanguages = ["fr", "es"])));
    await userEvent.click(button("Get started"));
    expect(button(/My language/).textContent).toContain("French");
    expect(button(/Other language/).textContent).toContain("Spanish");
  });

  it("follows a newer catalog until a language is chosen", async () => {
    languages.mockReturnValue(["de-DE"]);
    useLanguageCatalogStore.setState({ catalog: { ...EMBEDDED_CATALOG, languages: ["en", "fr"] } });
    try {
      render(<MainWindow />);
      await show(firstStart());
      await userEvent.click(button("Get started"));
      expect(button(/My language/).textContent).toContain("Choose");
      act(() => useLanguageCatalogStore.setState({ catalog: EMBEDDED_CATALOG }));
      expect(button(/My language/).textContent).toContain("German");
    } finally {
      useLanguageCatalogStore.setState({ catalog: EMBEDDED_CATALOG });
    }
  });

  it("moves the focus to the consent once the key is accepted", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    await toConnection();
    await userEvent.type(screen.getByLabelText("Gemini key"), "AIza-test");
    await userEvent.click(button("Check and save"));
    await userEvent.click(await screen.findByRole("button", { name: "Done" }));
    expect(heading().textContent).toBe("Before your first call");
    expect(document.activeElement).toBe(heading());
    expect(screen.getByRole("checkbox")).toBeTruthy();
  });

  it("keeps Continue off without a key", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    await toConnection();
    expect(heading().textContent).toBe("Connect Anyvox to Google");
    expect(button("Check and save")).toBeTruthy();
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect((button("Continue") as HTMLButtonElement).disabled).toBe(true);
  });

  it("asks for a free key by default, a paid one on demand", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.apiKeys = { free: false, paid: false, active: "free" };
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    await toConnection();
    const free = screen.getByRole("radio", { name: "Free" });
    expect(free.getAttribute("aria-checked")).toBe("true");
    expect(screen.getByText("You can add a paid key later in Settings.")).toBeTruthy();
    await userEvent.type(screen.getByLabelText("Gemini key"), "AIza-test");
    await userEvent.click(button("Check and save"));
    expect(calls("verify_and_store_api_key")).toEqual([{ slot: "free", key: "AIza-test" }]);
  });

  it("speaks of a later paid key only while the free slot is chosen", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.apiKeys = { free: false, paid: false, active: "free" };
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    await toConnection();
    const later = "You can add a paid key later in Settings.";
    await userEvent.click(screen.getByRole("radio", { name: "Paid" }));
    expect(screen.queryByText(later)).toBeNull();
    await userEvent.click(screen.getByRole("radio", { name: "Free" }));
    expect(screen.getByText(later)).toBeTruthy();
  });

  it("is not stuck after a failed check once a key shows up", async () => {
    answers("replayed", (command) =>
      command === "verify_and_store_api_key" ? Promise.reject("network") : undefined,
    );
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    await toConnection();
    await userEvent.type(screen.getByLabelText("Gemini key"), "AIza-test");
    await userEvent.click(button("Check and save"));
    await screen.findByRole("alert");
    // A key stored meanwhile (from the settings) lets the walkthrough go on.
    await show(
      firstStart((s) => {
        s.apiKeyPresent = true;
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    expect(heading().textContent).toBe("Before your first call");
  });

  it("keeps Continue off until the consent is given, then saves it", async () => {
    render(<MainWindow />);
    await show(firstStart((s) => (s.settings.languages = { mine: "fr", theirs: "en" })));
    await toConnection();
    expect(screen.getByText("Tell the people in the call")).toBeTruthy();
    const consent = screen.getByRole("checkbox", { name: /their voice is translated/ });
    expect((consent as HTMLInputElement).checked).toBe(false);
    expect((button("Continue") as HTMLButtonElement).disabled).toBe(true);

    await userEvent.click(consent);
    await userEvent.click(button("Continue"));
    expect(calls("set_consent_accepted")).toEqual([{ accepted: true }]);
    expect(heading().textContent).toBe("Try your voice");
  });

  it("remembers a consent already given", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
      }),
    );
    await toConnection();
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(true);
    await userEvent.click(button("Continue"));
    expect(calls("set_consent_accepted")).toEqual([]);
    expect(heading().textContent).toBe("Try your voice");
  });

  it("goes on to the calls with Skip, and finishes with Later without a cable", async () => {
    answers("replayed", (command) =>
      command === "cable_setup_status" ? { shipped: true, presence: "absent" } : undefined,
    );
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
      }),
    );
    await toConnection();
    await userEvent.click(button("Continue"));
    expect(screen.queryByRole("button", { name: "Finish" })).toBeNull();
    await userEvent.click(button("Skip"));
    await pastPeople();
    expect(calls("set_onboarding_done")).toEqual([]);
    expect(heading().textContent).toBe("For your calls");
    expect(document.activeElement).toBe(heading());
    expect(screen.getByText("Virtual cable not found.")).toBeTruthy();
    expect(await screen.findByRole("button", { name: "Install VB-CABLE" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Finish" })).toBeNull();
    await userEvent.click(button("Later"));
    expect(calls("set_onboarding_done")).toEqual([{ done: true }]);
    // Nothing tried: the mode is left alone.
    expect(calls("set_mode")).toEqual([]);
  });

  it("follows the cable and offers Finish once it is found", async () => {
    render(<MainWindow />);
    const ready = (change: (s: Snapshot) => void = () => {}) =>
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
        change(s);
      });
    await show(ready());
    await toConnection();
    await userEvent.click(button("Continue"));
    await userEvent.click(button("Skip"));
    await pastPeople();
    await show(
      ready((s) => {
        s.devices.virtualMic = {
          status: "ready",
          renderDevice: "CABLE Input",
          isDefaultMicrophone: true,
        };
      }),
    );
    expect(screen.getByText("Virtual cable found.")).toBeTruthy();
    expect(screen.getAllByRole("note").length).toBeGreaterThan(0);
    await userEvent.click(button("Finish"));
    expect(calls("set_onboarding_done")).toEqual([{ done: true }]);
  });

  it("says what Continue waits for", async () => {
    languages.mockReturnValue([]);
    render(<MainWindow />);
    await show(firstStart((s) => (s.apiKeyPresent = false)));
    await userEvent.click(button("Get started"));
    const next = button("Continue");
    const said = document.getElementById(next.getAttribute("aria-describedby") ?? "");
    expect(said?.textContent).toMatch(/^Choose .* to continue\.$/);

    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.settings.languages = { mine: "fr", theirs: "en" };
      }),
    );
    expect(button("Continue").getAttribute("aria-describedby")).toBeNull();
    await userEvent.click(button("Continue"));
    expect(screen.getByText("Save your key to continue.")).toBeTruthy();
  });

  it("is put off with Later, and comes back for the consent once a key is there", async () => {
    render(<MainWindow />);
    const start = (apiKeyPresent: boolean) =>
      firstStart((s) => {
        s.apiKeyPresent = apiKeyPresent;
        s.settings.languages = { mine: "fr", theirs: "en" };
      });
    await show(start(false));
    await toConnection();
    await userEvent.click(button("Later"));
    expect(screen.queryByRole("list", { name: "Steps" })).toBeNull();
    expect(screen.getByRole("tab", { name: "Call" })).toBeTruthy();
    // Nothing saved: the walkthrough is back at the next start.
    expect(calls("set_onboarding_done")).toEqual([]);

    await show(start(true));
    expect(heading().textContent).toBe("Before your first call");
    // A key without the consent: no way around it.
    expect(screen.queryByRole("button", { name: "Later" })).toBeNull();
    expect(document.activeElement).toBe(heading());

    // The consent saved, the walkthrough still goes on to its end.
    await userEvent.click(screen.getByRole("checkbox"));
    await userEvent.click(button("Continue"));
    await show(
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
      }),
    );
    expect(heading().textContent).toBe("Try your voice");
  });

  it("stays put off when the window comes back from the bubble", async () => {
    const noKey = firstStart((s) => (s.apiKeyPresent = false));
    const { unmount } = render(<MainWindow />);
    await show(noKey);
    await userEvent.click(button("Get started"));
    await userEvent.click(button("Later"));
    expect(calls("postpone_onboarding")).toEqual([undefined]);
    unmount();

    answers("postponed");
    render(<MainWindow />);
    await show(noKey);
    expect(screen.getByRole("tab", { name: "Call" })).toBeTruthy();
  });

  it("is shown again when the settings ask for it after Later", async () => {
    render(<MainWindow />);
    await show(firstStart((s) => (s.apiKeyPresent = false)));
    await userEvent.click(button("Get started"));
    await userEvent.click(button("Later"));
    expect(screen.getByRole("tab", { name: "Call" })).toBeTruthy();
    // Asked from the settings: Rust answers "replayed", the window comes forward.
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(screen.getByRole("heading", { level: 1 })).toBeTruthy();
  });

  it("is shown again once the settings that asked for it close", async () => {
    render(<MainWindow />);
    await show(firstStart((s) => (s.apiKeyPresent = false)));
    await userEvent.click(button("Get started"));
    await userEvent.click(button("Later"));
    await userEvent.click(button("Settings"));
    await userEvent.click(screen.getByRole("button", { name: /^General/ }));
    await userEvent.click(button("Show first use again"));
    expect(await screen.findByRole("button", { name: "Get started" })).toBeTruthy();
  });

  it("stops the try when the settings open over it", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
      }),
    );
    await toConnection();
    await userEvent.click(button("Continue"));
    expect(heading().textContent).toBe("Try your voice");
    await userEvent.click(button("Speak"));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
    act(() => useSettingsPage.getState().open("menu"));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }, { mode: "call" }]);
    act(() => useSettingsPage.getState().close());
    // The step is still there, its try over.
    expect(heading().textContent).toBe("Try your voice");
    expect(calls("set_mode")).toHaveLength(2);
  });

  it("keeps the languages chosen before Later", async () => {
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.apiKeyPresent = false;
        s.settings.recentLanguages = ["fr"];
      }),
    );
    await userEvent.click(button("Get started"));
    await userEvent.click(button("Later"));
    expect(calls("set_languages")).toEqual([{ languages: { mine: "en", theirs: "fr" } }]);
    expect(screen.getByRole("tab", { name: "Call" })).toBeTruthy();
  });

  it("comes back to the calls after a restart, once the rest is given", async () => {
    answers("unfinished");
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
      }),
    );
    expect(heading().textContent).toBe("For your calls");
    expect(document.activeElement).toBe(heading());
  });

  it("offers Continue once a sentence was heard, and goes back to the call mode", async () => {
    render(<MainWindow />);
    const ready = (change: (s: Snapshot) => void = () => {}) =>
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.settings.consentAccepted = true;
        change(s);
      });
    await show(ready());
    await toConnection();
    await userEvent.click(button("Continue"));

    await userEvent.click(button("Speak"));
    expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }]);
    await show(
      ready((s) => {
        s.mode = "tryVoice";
        s.sentence.phase = "playing";
      }),
    );
    await userEvent.click(button("Continue"));
    await pastPeople();
    expect(heading().textContent).toBe("For your calls");

    await show(snapshot((s) => (s.mode = "tryVoice")));
    await waitFor(() =>
      expect(calls("set_mode")).toEqual([{ mode: "tryVoice" }, { mode: "call" }]),
    );
  });

  it("shows no raw translation key in French", async () => {
    await act(() => i18n.changeLanguage("fr"));
    render(<MainWindow />);
    await show(
      firstStart((s) => {
        s.settings.languages = { mine: "fr", theirs: "en" };
        s.apiKeyPresent = true;
      }),
    );
    const raw = /\b(onboarding|settings|voicePerPerson|apiKey|tryVoice|languages)\.[A-Za-z.]+/;
    const texts = [document.body.textContent];
    await userEvent.click(button("Commencer"));
    texts.push(document.body.textContent);
    await userEvent.click(button("Continuer"));
    texts.push(document.body.textContent);
    await userEvent.click(screen.getByRole("checkbox"));
    await userEvent.click(button("Continuer"));
    texts.push(document.body.textContent);
    expect(heading().textContent).toBe("Essaie ta voix");
    await userEvent.click(button("Passer"));
    texts.push(document.body.textContent);
    expect(heading().textContent).toBe("Plusieurs personnes ?");
    await userEvent.click(button("Continuer"));
    texts.push(document.body.textContent);
    expect(heading().textContent).toBe("Pour tes appels");
    for (const text of texts) expect(text).not.toMatch(raw);
    expect(texts.join(" ")).toContain("Préviens les personnes de l'appel");
  });
});
