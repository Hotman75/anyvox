import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { BubbleWindow } from "./BubbleWindow";

const show = (change: (s: Snapshot) => void) =>
  act(() =>
    useEngine.setState({
      snapshot: snapshot((s) => {
        s.devices.appCaptureSupported = true;
        s.people.available = true;
        change(s);
      }),
      lastError: null,
    }),
  );
const button = () => screen.queryByRole("button", { name: "One voice per person" });

describe("BubblePeople", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("turns one voice per person on and off", async () => {
    render(<BubbleWindow />);
    show(() => {});
    expect(button()!.getAttribute("aria-pressed")).toBe("false");
    await userEvent.click(button()!);
    show((s) => void (s.settings.voicePerPerson = true));
    expect(button()!.getAttribute("aria-pressed")).toBe("true");
    await userEvent.click(button()!);
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }, { enabled: false }]);
  });

  it("says on hover why it gave up", () => {
    render(<BubbleWindow />);
    show((s) => {
      s.settings.voicePerPerson = true;
      s.people = { available: true, state: "fellBack", fallback: "tooSlow" };
    });
    expect(button()!.title).toContain("your computer can't keep up");
  });

  it("is absent where nobody else is heard, or without its files", () => {
    render(<BubbleWindow />);
    show((s) => void (s.mode = "speak"));
    expect(button()).toBeNull();
    show((s) => void (s.settings.callScope = "mine"));
    expect(button()).toBeNull();
    show((s) => void (s.people.available = false));
    expect(button()).toBeNull();
  });
});
