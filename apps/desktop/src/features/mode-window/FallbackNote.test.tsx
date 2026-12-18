import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { People } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { FallbackNote } from "./FallbackNote";

const SLOW: People = { available: true, state: "fellBack", fallback: "tooSlow" };
const onRetry = vi.fn();
const note = (state: People) => <FallbackNote state={state} onRetry={onRetry} />;
const shown = () => screen.queryByRole("status")?.textContent ?? null;

describe("FallbackNote", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    onRetry.mockReset();
    useEngine.setState({ fallbackDismissed: false });
  });

  it("tells why everyone has the same voice again", () => {
    const view = render(note({ ...SLOW, state: "on", fallback: null }));
    expect(shown()).toBeNull();
    view.rerender(note(SLOW));
    expect(shown()).toContain("your computer can't keep up");
    view.rerender(note({ ...SLOW, fallback: "sessionRefused" }));
    expect(shown()).toContain("Google refused one more connection");
    view.rerender(note({ ...SLOW, fallback: "unavailable" }));
    expect(shown()).toContain("could not start");
  });

  it("offers to try again", async () => {
    render(note(SLOW));
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("stays closed, the settings looked at meanwhile, until it gives up anew", async () => {
    const view = render(note(SLOW));
    await userEvent.click(screen.getByRole("button", { name: i18n.t("common.dismiss") }));
    expect(shown()).toBeNull();
    view.unmount();
    render(note(SLOW));
    expect(shown()).toBeNull();
    act(() => useEngine.setState({ fallbackDismissed: false }));
    expect(shown()).toContain("can't keep up");
  });
});
