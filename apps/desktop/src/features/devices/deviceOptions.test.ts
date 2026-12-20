import { describe, expect, it } from "vitest";
import type { Device } from "../../ipc/types";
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

  it("offers and names what other programs make, as an output or a microphone", () => {
    const labels = (flow: Device["flow"]) =>
      deviceOptions([dev("s", "Surround", { kind: "software", flow, isDefault: true })], null, text).map(
        (o) => o.label,
      );
    expect(labels("render")).toEqual(["Default · Surround", "Surround"]);
    expect(labels("capture")).toEqual(["Default · Surround", "Surround"]);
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
