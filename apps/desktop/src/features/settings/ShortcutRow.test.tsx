import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { calls, invokeMock } from "../../test/tauri";
import { ShortcutRow } from "./ShortcutRow";

const SUSPENDED = { suspended: true };
const RESUMED = { suspended: false };

/** Answers of the shell: the refusal of a change, the state of the saved one. */
function shell({ refused = null, problem = null }: { refused?: string | null; problem?: string | null }) {
  invokeMock.mockImplementation((command) => {
    if (command === "set_toggle_shortcut" && refused) return Promise.reject(refused);
    return Promise.resolve(command === "toggle_shortcut_problem" ? problem : undefined);
  });
}
const keyCap = () => screen.getByRole("button", { name: /^Start \/ stop shortcut/ });
const ctrlShiftY = { key: "Y", code: "KeyY", ctrlKey: true, shiftKey: true };

describe("ShortcutRow", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    shell({});
  });

  it("captures a new shortcut, the current one released meanwhile", async () => {
    render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    expect(keyCap().textContent).toBe("Ctrl + Alt + T");
    await userEvent.click(keyCap());
    expect(keyCap().textContent).toBe("Press the keys");
    fireEvent.keyDown(keyCap(), ctrlShiftY);
    await waitFor(() =>
      expect(calls("suspend_toggle_shortcut")).toEqual([RESUMED, SUSPENDED, RESUMED]),
    );
    expect(calls("set_toggle_shortcut")).toEqual([{ shortcut: "Ctrl+Shift+Y" }]);
    const order = invokeMock.mock.calls.map(([name]) => name);
    expect(order.indexOf("set_toggle_shortcut")).toBeLessThan(
      order.lastIndexOf("suspend_toggle_shortcut"),
    );
  });

  it("cancels on Escape and when the focus leaves", async () => {
    render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    await userEvent.click(keyCap());
    fireEvent.keyDown(keyCap(), { key: "Escape", code: "Escape" });
    expect(keyCap().textContent).toBe("Ctrl + Alt + T");
    await userEvent.click(keyCap());
    fireEvent.blur(keyCap());
    expect(keyCap().textContent).toBe("Ctrl + Alt + T");
    await waitFor(() =>
      expect(calls("suspend_toggle_shortcut")).toEqual([RESUMED, SUSPENDED, RESUMED, SUSPENDED, RESUMED]),
    );
    expect(calls("set_toggle_shortcut")).toEqual([]);
  });

  it("takes the shortcut back when the section is left during a capture", async () => {
    const { unmount } = render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    await userEvent.click(keyCap());
    unmount();
    await waitFor(() =>
      expect(calls("suspend_toggle_shortcut")).toEqual([RESUMED, SUSPENDED, RESUMED]),
    );
  });

  it("takes back first what a page gone during a capture left released", async () => {
    render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    await waitFor(() => expect(calls("toggle_shortcut_problem")).toHaveLength(1));
    expect(invokeMock.mock.calls.slice(0, 2).map(([name]) => name)).toEqual([
      "suspend_toggle_shortcut",
      "toggle_shortcut_problem",
    ]);
    expect(calls("suspend_toggle_shortcut")).toEqual([RESUMED]);
  });

  it("goes on capturing after a key that will not do", async () => {
    render(<ShortcutRow shortcut={null} />);
    expect(keyCap().textContent).toBe("None");
    await userEvent.click(keyCap());
    fireEvent.keyDown(keyCap(), { key: "y", code: "KeyY" });
    expect(screen.getByRole("alert").textContent).toContain("Ctrl, Alt or Windows");
    fireEvent.keyDown(keyCap(), { key: "AltGraph", code: "AltRight" });
    expect(screen.getByRole("alert").textContent).toContain("AltGr");
    fireEvent.keyDown(keyCap(), ctrlShiftY);
    expect(screen.queryByRole("alert")).toBeNull();
    await waitFor(() => expect(calls("set_toggle_shortcut")).toHaveLength(1));
  });

  it("removes the shortcut", async () => {
    render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    await userEvent.click(screen.getByRole("button", { name: "Remove the shortcut" }));
    await waitFor(() => expect(calls("set_toggle_shortcut")).toEqual([{ shortcut: null }]));
  });

  it("says that another application has the shortcut and that the old one stays", async () => {
    shell({ refused: "shortcut_taken" });
    render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    await userEvent.click(keyCap());
    fireEvent.keyDown(keyCap(), ctrlShiftY);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Another application already uses this shortcut.");
    expect(alert.textContent).toContain("Ctrl + Alt + T stays active.");
  });

  it("shows that the saved shortcut could not be taken at start-up", async () => {
    shell({ problem: "shortcut_taken" });
    render(<ShortcutRow shortcut="Ctrl+Alt+T" />);
    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Ctrl + Alt + T does not work right now.");
  });

  it("says why a pause shortcut saved on the other one's keys stays inactive", async () => {
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "pause_shortcut_problem" ? "shortcut_duplicate" : undefined),
    );
    render(<ShortcutRow shortcut="Ctrl+Alt+T" role="pause" others={{ toggle: "Ctrl+Alt+T" }} />);
    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Ctrl + Alt + T does not work right now.");
    expect(status.textContent).toContain("Another Anyvox shortcut already uses these keys.");
  });

  it("works again once the other shortcut left its keys", async () => {
    let problem: string | null = "shortcut_duplicate";
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "pause_shortcut_problem" ? problem : undefined),
    );
    const row = (toggle: string) => (
      <ShortcutRow shortcut="Ctrl+Alt+T" role="pause" others={{ toggle }} />
    );
    const view = render(row("Ctrl+Alt+T"));
    await screen.findByRole("status");
    problem = null;
    view.rerender(row("Ctrl+Shift+Y"));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  });

  it("saves the pause shortcut apart, never on the keys of the other one", async () => {
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "pause_shortcut_problem" ? null : undefined),
    );
    render(<ShortcutRow shortcut={null} role="pause" others={{ toggle: "Ctrl+Shift+Y" }} />);
    const pauseCap = () => screen.getByRole("button", { name: /^Pause \/ resume shortcut/ });
    expect(pauseCap().textContent).toBe("None");
    await userEvent.click(pauseCap());
    fireEvent.keyDown(pauseCap(), ctrlShiftY);
    expect(screen.getByRole("alert").textContent).toBe(
      "This shortcut already starts or stops the translation. Choose another one.",
    );
    fireEvent.keyDown(pauseCap(), { key: "P", code: "KeyP", ctrlKey: true, altKey: true });
    await waitFor(() =>
      expect(calls("set_pause_shortcut")).toEqual([{ shortcut: "Ctrl+Alt+P" }]),
    );
    expect(calls("set_toggle_shortcut")).toEqual([]);
    expect(calls("pause_shortcut_problem").length).toBeGreaterThan(0);
    expect(calls("toggle_shortcut_problem")).toEqual([]);
  });

  it("says which of the other shortcuts has the keys", async () => {
    const others = { pause: "Ctrl+Alt+P", typed: "Ctrl+Shift+Y" };
    render(<ShortcutRow shortcut={null} others={others} />);
    await userEvent.click(keyCap());
    fireEvent.keyDown(keyCap(), ctrlShiftY);
    expect(screen.getByRole("alert").textContent).toBe(
      "This shortcut already opens the typed translation. Choose another one.",
    );
    fireEvent.keyDown(keyCap(), { key: "P", code: "KeyP", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert").textContent).toContain("already pauses the translation");
    expect(calls("set_toggle_shortcut")).toEqual([]);
  });

  it("saves the typed translation shortcut with its own command", async () => {
    render(<ShortcutRow shortcut="Ctrl+Alt+K" role="typed" />);
    const cap = () => screen.getByRole("button", { name: /^Typed translation shortcut/ });
    await userEvent.click(cap());
    fireEvent.keyDown(cap(), ctrlShiftY);
    await waitFor(() =>
      expect(calls("set_typed_shortcut")).toEqual([{ shortcut: "Ctrl+Shift+Y" }]),
    );
    expect(calls("set_toggle_shortcut")).toEqual([]);
  });
});
