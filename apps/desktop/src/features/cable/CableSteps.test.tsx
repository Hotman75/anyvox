import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { CableSetupStatus } from "../../ipc/types";
import { invokeMock } from "../../test/tauri";
import { CableSetup } from "./CableSetup";
import { CableSteps } from "./CableSteps";

let presence: CableSetupStatus["presence"];

const show = async (view: React.ReactElement) => {
  render(view);
  await act(async () => {});
};
const steps = () => screen.getAllByRole("listitem").map((item) => item.textContent);

describe("CableSteps", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    presence = "absent";
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "cable_setup_status" ? { shipped: true, presence } : "hidden"),
    );
  });

  it("no longer asks to install the cable once it is installed", async () => {
    await show(<CableSteps guide framed />);
    expect(steps()[0]).toMatch(/Install VB-CABLE/);
    await userEvent.click(screen.getByRole("button", { name: "Install VB-CABLE" }));
    expect(steps()).toHaveLength(3);
    expect(steps()[0]).toMatch(/Restart your computer/);
    expect(document.activeElement).toBe(screen.getByRole("status"));
  });

  it("leaves no empty band when there is nothing to say", async () => {
    presence = "ready";
    await show(<CableSteps guide={false} framed />);
    expect(screen.queryByRole("note")).toBeNull();
  });

  it.each<CableSetupStatus["presence"]>(["absent", "hidden", "ready"])(
    "keeps the other way out when the cable is %s",
    async (found) => {
      presence = found;
      await show(<CableSetup more={<button type="button">Audio settings</button>} />);
      expect(screen.getAllByRole("button", { name: "Audio settings" })).toHaveLength(1);
    },
  );
});
