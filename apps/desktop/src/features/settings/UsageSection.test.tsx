import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Snapshot } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { UsageSection } from "./UsageSection";

const used = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.usage.session.costUsdMicros = 4_000;
    s.usage.today.costUsdMicros = 620_000;
    s.usage.month.costUsdMicros = 4_100_000;
    s.usage.month.sentAudioMs = 22_200_000;
    s.usage.peakInputPerMinute = 2_400;
    change(s);
  });
const paid = () =>
  used((s) => {
    s.apiKeys = { free: true, paid: true, active: "paid" };
    s.settings.monthlyCapUsdMicros = 10_000_000;
  });
const show = (s: Snapshot, onOpenKey = () => {}) =>
  render(<UsageSection snapshot={s} onOpenKey={onOpenKey} />);

describe("UsageSection", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    invokeMock.mockResolvedValue(undefined);
  });

  it("shows the free tier's limits and never an amount", async () => {
    const openKey = vi.fn();
    const { container } = show(used(), openKey);
    expect(container.textContent).not.toContain("$");
    expect(screen.getByText("6 h 10 min")).toBeTruthy();
    expect(screen.getByText("Today's peak: 12% of the limit")).toBeTruthy();
    const bar = screen.getByRole("progressbar", { name: "Rate per minute" });
    expect((bar as HTMLProgressElement).value).toBeCloseTo(0.12);
    expect(screen.queryByRole("textbox")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Learn more" }));
    expect(openKey).toHaveBeenCalledOnce();
  });

  it("shows a paid key's cost in dollars, with the date of the prices", () => {
    show(paid());
    expect(screen.getByText("< $0.01")).toBeTruthy();
    expect(screen.getByText("$0.62")).toBeTruthy();
    expect(screen.getByText("$4.10")).toBeTruthy();
    expect(screen.getByText("6 h 10 min")).toBeTruthy();
    expect(screen.getByText(/prices of December 15, 2026/)).toBeTruthy();
    expect(screen.queryByRole("progressbar")).toBeNull();
  });

  it("saves the thresholds on Enter or when left, once", async () => {
    show(paid());
    const daily = screen.getByRole("textbox", { name: "Daily threshold" });
    await userEvent.type(daily, "1,5{Enter}");
    await userEvent.tab();
    expect(calls("set_daily_cap")).toEqual([{ capUsdMicros: 1_500_000 }]);
    const monthly = screen.getByRole("textbox", { name: "Monthly threshold" });
    expect((monthly as HTMLInputElement).value).toBe("$10.00");
    await userEvent.clear(monthly);
    await userEvent.tab();
    expect(calls("set_monthly_cap")).toEqual([{ capUsdMicros: null }]);
  });

  it("refuses what is not an amount and shows the saved one again", async () => {
    show(paid());
    const monthly = screen.getByRole("textbox", { name: "Monthly threshold" });
    await userEvent.clear(monthly);
    await userEvent.type(monthly, "1,000{Enter}");
    expect((monthly as HTMLInputElement).value).toBe("$10.00");
    expect(calls("set_monthly_cap")).toEqual([]);
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  it("tells that past usage is not read, until it is", () => {
    const { rerender } = show(used((s) => void (s.savedUsage = "unread")));
    expect(screen.getByRole("status").textContent).toContain("cannot be read right now");
    // Goes by itself: nothing to close.
    expect(screen.queryByRole("button", { name: i18n.t("common.dismiss") })).toBeNull();
    rerender(<UsageSection snapshot={used()} onOpenKey={() => {}} />);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("tells that usage was reset, until closed", async () => {
    show(used((s) => void (s.savedUsage = "reset")));
    expect(screen.getByRole("status").textContent).toContain("starts again from zero");
    await userEvent.click(screen.getByRole("button", { name: i18n.t("common.dismiss") }));
    expect(calls("dismiss_usage_reset")).toEqual([undefined]);
  });

  it("switches the notification and the stop at the cap", async () => {
    show(paid());
    await userEvent.click(screen.getByRole("switch", { name: "Tell me with a notification" }));
    await userEvent.click(screen.getByRole("switch", { name: "Stop translating at the cap" }));
    expect(calls("set_notify_spending")).toEqual([{ enabled: false }]);
    expect(calls("set_stop_at_cap")).toEqual([{ enabled: false }]);
  });
});
