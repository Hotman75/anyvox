import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { ModeView } from "../../lib/modeView";
import { StartBlock } from "./StartBlock";

const show = (view: ModeView, extra: Partial<Parameters<typeof StartBlock>[0]> = {}) => {
  const onToggle = vi.fn();
  render(
    <StartBlock
      mode="call"
      view={view}
      elapsedMs={65_000}
      onToggle={onToggle}
      onAction={() => {}}
      {...extra}
    />,
  );
  return onToggle;
};

const power = () =>
  screen.getByRole("button", { name: /translating/ }) as HTMLButtonElement;

describe("StartBlock", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("starts when ready, with the hint of the mode", async () => {
    const onToggle = show({ kind: "off", notes: [] }, { mode: "listen" });
    expect(screen.getByText("The translation plays in your headphones")).toBeTruthy();
    expect(screen.getByText("Ready")).toBeTruthy();
    await userEvent.click(power());
    expect(onToggle).toHaveBeenCalledTimes(1);
  });

  it("says the languages are the same", () => {
    show({ kind: "off", notes: [] }, { sameLanguage: true });
    expect(screen.getByText("Same language on both sides")).toBeTruthy();
  });

  it.each([
    [{ kind: "needsLanguages" }, "Choose both languages to start"],
    [{ kind: "unsupported" }, /Windows 11 is needed/],
  ] as const)("cannot start while %o", (view, text) => {
    show(view as ModeView);
    expect(power().disabled).toBe(true);
    expect(screen.getByText(text)).toBeTruthy();
    expect(screen.getByText("Not ready")).toBeTruthy();
  });

  it("starts while the app is still to choose: pressing Start asks which one", () => {
    show({ kind: "needsApp" });
    expect(power().disabled).toBe(false);
    expect(screen.getByText("You'll choose the app when you start")).toBeTruthy();
    expect(screen.getByText("Ready")).toBeTruthy();
  });

  it("does not say ready under a message that tells what is wrong", () => {
    render(
      <StartBlock
        mode="call"
        view={{ kind: "off", notes: [] }}
        elapsedMs={0}
        attention
        onToggle={() => {}}
        onAction={() => {}}
      />,
    );
    expect(screen.queryByText("Ready")).toBeNull();
    expect(screen.getByText("See the message below")).toBeTruthy();
    // Trying again stays possible: the device may be back.
    expect(power().disabled).toBe(false);
  });

  it("shows the notes of a lane that waits", () => {
    show({ kind: "off", notes: ["listenWaitsForApp"] });
    expect(screen.getByText(/Without the call app, only your voice/)).toBeTruthy();
    expect(power().disabled).toBe(false);
  });

  it("shows the timer, the stop hint and the delay while live", async () => {
    const onToggle = show(
      { kind: "live", connection: "ok", retry: null, notes: [] },
      { delayMs: 1200 },
    );
    expect(screen.getByRole("timer").textContent).toBe("1:05");
    expect(screen.getByText("Press to stop")).toBeTruthy();
    expect(screen.getByText("Delay: 1.2 s")).toBeTruthy();
    await userEvent.click(power());
    expect(onToggle).toHaveBeenCalledTimes(1);
  });

  it("announces a weak connection, a connection in progress and a retry", () => {
    const { unmount } = render(
      <StartBlock
        mode="call"
        view={{ kind: "live", connection: "slow", retry: null, notes: [] }}
        elapsedMs={0}
        onToggle={() => {}}
        onAction={() => {}}
      />,
    );
    expect(screen.getByText("The translation arrives later than usual")).toBeTruthy();
    unmount();
    const second = render(
      <StartBlock
        mode="call"
        view={{ kind: "live", connection: "connecting", retry: null, notes: [] }}
        elapsedMs={0}
        onToggle={() => {}}
        onAction={() => {}}
      />,
    );
    expect(screen.getByText("Connecting…")).toBeTruthy();
    second.unmount();
    render(
      <StartBlock
        mode="call"
        view={{ kind: "live", connection: "slow", retry: "internet", notes: [] }}
        elapsedMs={0}
        onToggle={() => {}}
        onAction={() => {}}
      />,
    );
    expect(screen.getByText("No Internet connection: trying again")).toBeTruthy();
  });

  it("greys Start out when impossible, with the reason and its fix under it", async () => {
    const onAction = vi.fn();
    const { unmount } = render(
      <StartBlock
        mode="call"
        view={{ kind: "impossible", cause: "noKey", on: false }}
        elapsedMs={0}
        onToggle={() => {}}
        onAction={onAction}
      />,
    );
    expect(screen.getByRole("alert").textContent).toContain("No key saved");
    expect(power().disabled).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: "Add my key" }));
    expect(onAction).toHaveBeenCalledWith({ kind: "settings", section: "key" });
    unmount();
    const onToggle = vi.fn();
    render(
      <StartBlock
        mode="call"
        view={{ kind: "impossible", cause: "quota", on: true }}
        elapsedMs={0}
        onToggle={onToggle}
        onAction={() => {}}
      />,
    );
    await userEvent.click(power());
    expect(onToggle).toHaveBeenCalledTimes(1);
  });

  it("offers a pause while translating, and says when it is paused", () => {
    const live: ModeView = { kind: "live", connection: "slow", retry: null, notes: [] };
    show(live);
    expect(screen.getByRole("button", { name: "Pause translation" })).toBeTruthy();
    expect(screen.queryByText("Paused")).toBeNull();
  });

  it("tells the pause in place of the connection", () => {
    const live: ModeView = { kind: "live", connection: "slow", retry: null, notes: [] };
    show(live, { paused: true });
    expect(screen.getByRole("button", { name: "Resume translation" })).toBeTruthy();
    const status = screen.getAllByRole("status").map((s) => s.textContent);
    expect(status).toContain("Paused");
    expect(screen.queryByText("Running late")).toBeNull();
    expect(screen.getByText("Nothing is sent or translated until you resume")).toBeTruthy();
    // Stopping stays where it was.
    expect(screen.getByRole("button", { name: "Stop translating" })).toBeTruthy();
  });

  it("offers no pause while off", () => {
    show({ kind: "off", notes: [] });
    expect(screen.queryByRole("button", { name: "Pause translation" })).toBeNull();
  });
});
