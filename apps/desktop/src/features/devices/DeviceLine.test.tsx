import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Device } from "../../ipc/types";
import { DeviceLine } from "./DeviceLine";
import { deviceOptions, inUseNames, WINDOWS_DEFAULT } from "./deviceOptions";

const dev = (id: string, name: string, extra: Partial<Device> = {}): Device => ({
  id,
  name,
  flow: "capture",
  kind: "physical",
  isDefault: false,
  ...extra,
});
const MICS = [
  dev("usb", "USB headset mic", { isDefault: true }),
  dev("built", "Laptop mic"),
  dev("cable", "CABLE Output", { kind: "virtual" }),
];

describe("deviceOptions", () => {
  const text = { windowsDefault: "Default", windowsDefaultNamed: (n: string) => `Default · ${n}` };

  it("names the default from the list, or from the device in use first", () => {
    expect(deviceOptions(MICS, null, text)[0]).toEqual({
      value: WINDOWS_DEFAULT,
      label: "Default · USB headset mic",
    });
    expect(deviceOptions(MICS, "Laptop mic", text)[0]?.label).toBe("Default · Laptop mic");
    expect(deviceOptions([], null, text)[0]?.label).toBe("Default");
  });

  it("never offers the virtual cable", () => {
    expect(deviceOptions(MICS, null, text).map((o) => o.label)).toEqual([
      "Default · USB headset mic",
      "USB headset mic",
      "Laptop mic",
    ]);
  });
});

describe("inUseNames", () => {
  it("names the default when following Windows, another device when used instead", () => {
    const used = { id: "built", name: "Laptop mic" };
    expect(inUseNames(null, used)).toEqual({ inUseName: "Laptop mic", usedName: null });
    expect(inUseNames("built", used)).toEqual({ inUseName: null, usedName: null });
    expect(inUseNames("usb", used)).toEqual({ inUseName: null, usedName: "Laptop mic" });
    expect(inUseNames("usb", null)).toEqual({ inUseName: null, usedName: null });
  });
});

describe("DeviceLine", () => {
  it("says which device is used instead of the chosen one", () => {
    render(
      <DeviceLine
        kind="input"
        label="Microphone"
        devices={MICS}
        value="usb"
        usedName="Laptop mic"
        onChange={() => {}}
      />,
    );
    expect(screen.getByText("In use: Laptop mic")).toBeTruthy();
  });

  beforeEach(() => void i18n.changeLanguage("en"));

  it("shows the real name behind the Windows default", () => {
    render(
      <DeviceLine kind="input" label="Microphone" devices={MICS} value={null} onChange={() => {}} />,
    );
    expect(screen.getByRole("button", { name: /Microphone/ }).textContent).toBe(
      "Windows default · USB headset mic",
    );
  });

  it("shows the chosen device, and picks another one or the default", async () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <DeviceLine kind="input" label="Microphone" devices={MICS} value="built" onChange={onChange} />,
    );
    expect(screen.getByRole("button").textContent).toBe("Laptop mic");
    await userEvent.click(screen.getByRole("button"));
    await userEvent.click(screen.getByRole("option", { name: "USB headset mic" }));
    expect(onChange).toHaveBeenLastCalledWith("usb");
    rerender(
      <DeviceLine kind="input" label="Microphone" devices={MICS} value="built" onChange={onChange} />,
    );
    await userEvent.click(screen.getByRole("button"));
    await userEvent.click(screen.getByRole("option", { name: /Windows default/ }));
    expect(onChange).toHaveBeenLastCalledWith(null);
  });

  it("says when the chosen device is gone", () => {
    render(
      <DeviceLine kind="output" label="Headphones" devices={[]} value="gone" onChange={() => {}} />,
    );
    expect(screen.getByRole("button").textContent).toBe("Chosen output not connected");
  });

  it("is turned off with its reason", async () => {
    render(
      <DeviceLine
        kind="output"
        label="Headphones"
        devices={MICS}
        value={null}
        disabled
        disabledReason="Not available here"
        onChange={() => {}}
      />,
    );
    const button = screen.getByRole("button") as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(button.getAttribute("aria-describedby")).toBe(screen.getByText("Not available here").id);
  });
});
