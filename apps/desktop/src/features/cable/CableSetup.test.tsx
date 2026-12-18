import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { CableSetupStatus } from "../../ipc/types";
import { calls, invokeMock } from "../../test/tauri";
import { CableSetup } from "./CableSetup";

let status: CableSetupStatus;
let install: () => Promise<unknown>;
let lead: string | undefined;

const show = async (change: Partial<CableSetupStatus> = {}) => {
  status = { shipped: true, presence: "absent", ...change };
  const view = render(<CableSetup lead={lead && <p>{lead}</p>} />);
  await act(async () => {});
  return view;
};
const installButton = () => screen.queryByRole("button", { name: "Install VB-CABLE" });
const pageButton = () => screen.queryByRole("button", { name: "Open the official page" });

describe("CableSetup", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    lead = undefined;
    install = () => Promise.resolve("ready");
    invokeMock.mockImplementation((command) => {
      if (command === "cable_setup_status") return Promise.resolve(status);
      if (command === "install_cable") return install();
      return Promise.resolve();
    });
  });

  it("names VB-Audio's donationware and installs it only when asked", async () => {
    const { container } = await show();
    expect(screen.getByText(/donationware by VB-Audio \(www\.vb-cable\.com\)/)).toBeTruthy();
    expect(pageButton()).toBeNull();
    expect(calls("install_cable")).toEqual([]);
    await userEvent.click(installButton()!);
    expect(calls("install_cable")).toHaveLength(1);
    expect(container.innerHTML).toBe("");
  });

  it("asks once while VB-Audio's window is open, and keeps the keyboard there", async () => {
    let end = (_: string) => {};
    install = () => new Promise((resolve) => (end = resolve));
    await show();
    await userEvent.click(installButton()!);
    const running = screen.getByRole("button", { name: "Installing…" });
    expect(running.getAttribute("aria-disabled")).toBe("true");
    expect(document.activeElement).toBe(running);
    await userEvent.click(running);
    expect(calls("install_cable")).toHaveLength(1);
    await act(async () => end("hidden"));
    // The keyboard goes on from what took the place of the button.
    expect(document.activeElement).toBe(screen.getByText(/^Restart your computer/));
    expect(installButton()).toBeNull();
  });

  it("can be tried again after a refusal", async () => {
    install = () => Promise.reject("cable_declined");
    await show();
    await userEvent.click(installButton()!);
    expect(screen.getByRole("alert").textContent).toMatch(/not given permission/);
    // The user's own choice is not shown as a failure.
    expect(screen.getByRole("alert").classList.contains("err")).toBe(false);
    expect(installButton()).toBeTruthy();
    expect(pageButton()).toBeNull();
  });

  it.each(["cable_untrusted", "cable_failed", "cable_not_shipped"])(
    "leads to the official page after %s",
    async (code) => {
      install = () => Promise.reject(code);
      await show();
      await userEvent.click(installButton()!);
      expect(screen.getByRole("alert").classList.contains("err")).toBe(true);
      await userEvent.click(pageButton()!);
      expect(calls("open_cable_page")).toHaveLength(1);
    },
  );

  it.each<Partial<CableSetupStatus>>([{ shipped: false }, { presence: "unknown" }])(
    "offers only the official page with %o",
    async (change) => {
      await show(change);
      expect(installButton()).toBeNull();
      expect(pageButton()).toBeTruthy();
    },
  );

  it("reads the cable again when the window comes back", async () => {
    const { container } = await show();
    status = { shipped: true, presence: "ready" };
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(container.innerHTML).toBe("");
  });

  it("tells to run the setup as administrator when it comes from the official page", async () => {
    await show({ shipped: false });
    expect(screen.getByText(/as administrator/)).toBeTruthy();
  });

  it("says only to restart once installed", async () => {
    lead = "Cable not found";
    install = () => Promise.resolve("hidden");
    await show();
    expect(screen.getByText(lead)).toBeTruthy();
    await userEvent.click(installButton()!);
    expect(screen.queryByText(lead)).toBeNull();
    expect(screen.getByRole("status").textContent).toBe(
      "Restart your computer to finish installing VB-CABLE. Already done? See the audio settings.",
    );
  });

  it("shows nothing when the status cannot be read", async () => {
    invokeMock.mockRejectedValue("unknown");
    expect((await show()).container.innerHTML).toBe("");
  });
});
