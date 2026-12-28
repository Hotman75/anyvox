import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { TypedWindow } from "./TypedWindow";

function open(edit?: (s: Snapshot) => void) {
  useEngine.setState({
    snapshot: snapshot((s) => {
      s.settings.languages = { mine: "fr", theirs: "en" };
      edit?.(s);
    }),
  });
  return render(<TypedWindow />);
}
const field = () => screen.getByRole("textbox");

describe("TypedWindow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));
  afterEach(() => useEngine.setState({ snapshot: null }));

  it("is see-through around the card, only while it shows", () => {
    const view = open();
    expect(document.documentElement.classList.contains("view-typed")).toBe(true);
    view.unmount();
    expect(document.documentElement.classList.contains("view-typed")).toBe(false);
  });

  it("is ready to type at once, and when its window comes back", () => {
    open();
    expect(document.activeElement).toBe(field());
    act(() => field().blur());
    fireEvent.focus(window);
    expect(document.activeElement).toBe(field());
  });

  it("closes on Escape, but not while a word is being composed", async () => {
    open();
    fireEvent.keyDown(field(), { key: "Escape", isComposing: true });
    expect(calls("close_typed_window")).toHaveLength(0);
    fireEvent.keyDown(field(), { key: "Escape" });
    await waitFor(() => expect(calls("close_typed_window")).toHaveLength(1));
  });

  it("closes on Escape before the languages are chosen too", async () => {
    open((s) => {
      s.settings.languages = null;
    });
    expect(field()).toHaveProperty("disabled", true);
    fireEvent.keyDown(document.body, { key: "Escape" });
    await waitFor(() => expect(calls("close_typed_window")).toHaveLength(1));
  });

  it("says why a button did nothing", async () => {
    invokeMock.mockImplementation((command) =>
      command === "set_typed_pinned" ? Promise.reject("engine_stopped") : Promise.resolve(),
    );
    open();
    await userEvent.click(screen.getByRole("button", { name: "Always on top" }));
    expect(await screen.findByText("Anyvox is shutting down.")).toBeTruthy();
  });

  it("is pinned or released, and closed, with its buttons", async () => {
    open();
    const pin = screen.getByRole("button", { name: "Always on top" });
    expect(pin.getAttribute("aria-pressed")).toBe("true");
    await userEvent.click(pin);
    expect(calls("set_typed_pinned")).toEqual([{ pinned: false }]);
    await userEvent.click(screen.getByRole("button", { name: "Close the typed translation" }));
    expect(calls("close_typed_window")).toHaveLength(1);
  });
});
