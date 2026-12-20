import { describe, expect, it } from "vitest";
import type { Device, Snapshot } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { outputView } from "./outputView";

const device = (id: string, change: Partial<Device> = {}): Device => ({
  id,
  name: `${id} name`,
  flow: "render",
  kind: "physical",
  isDefault: false,
  ...change,
});
const used = (id: string) => ({ id, name: `${id} name` });

const SPEAKERS = device("speakers", { isDefault: true });
const USB = device("usb");
const CABLE = device("cable", { kind: "virtual" });

/** Speak is the engine's mode, playing on `inUse`. */
const speaking = (chosen: string | null, inUse: string | null) =>
  snapshot((s) => {
    s.mode = "speak";
    s.settings.speakOutput = { kind: "device", deviceId: chosen };
    s.devices.render = [SPEAKERS, USB, CABLE];
    s.devices.virtualMic = { status: "ready", renderDevice: "cable", isDefaultMicrophone: false };
    s.devices.inUse.voiceOutput = inUse === null ? null : used(inUse);
  });

describe("outputView of the engine's mode", () => {
  it.each([
    ["the Windows default", null, "speakers", { kind: "windowsDefault", name: "speakers name" }],
    ["the chosen device", "usb", "usb", { kind: "device", name: "usb name" }],
    ["the virtual cable", "cable", "cable", { kind: "cable", name: "cable name" }],
    ["another one for the chosen", "gone", "speakers", { kind: "instead", name: "speakers name", of: "device" }],
    ["another one for the cable", "cable", "speakers", { kind: "instead", name: "speakers name", of: "cable" }],
    ["the chosen one gone", "gone", null, { kind: "missing" }],
    ["nothing to play on", null, null, { kind: "none" }],
  ])("tells %s", (_name, chosen, inUse, view) => {
    expect(outputView(speaking(chosen, inUse), "speak")).toEqual(view);
  });

  it("tells the file, whatever the devices", () => {
    const s = speaking(null, "speakers");
    s.settings.speakOutput = { kind: "file" };
    expect(outputView(s, "speak")).toEqual({ kind: "file" });
  });

  it("reads the headphones when listening", () => {
    const s = speaking("usb", "usb");
    s.mode = "listen";
    s.devices.inUse = { microphone: null, voiceOutput: null, listenOutput: used("speakers") };
    expect(outputView(s, "listen")).toEqual({ kind: "windowsDefault", name: "speakers name" });
  });
});

describe("outputView of a mode only looked at", () => {
  const looked = (headphones: string | null, change: (s: Snapshot) => void = () => {}) => {
    const s = speaking(null, "usb");
    s.settings.headphones = headphones;
    change(s);
    return outputView(s, "listen");
  };

  it("finds the device the engine would use", () => {
    expect(looked(null)).toEqual({ kind: "windowsDefault", name: "speakers name" });
    expect(looked("usb")).toEqual({ kind: "device", name: "usb name" });
    expect(looked("gone")).toEqual({ kind: "instead", name: "speakers name", of: "device" });
    expect(looked("cable")).toEqual({ kind: "instead", name: "speakers name", of: "cable" });
  });

  it("speaks to the cable when it is chosen", () => {
    const s = speaking("cable", null);
    s.mode = "call";
    expect(outputView(s, "speak")).toEqual({ kind: "cable", name: "cable name" });
  });

  it("takes a default made by another program", () => {
    const surround = device("surround", { kind: "software", isDefault: true });
    expect(looked(null, (s) => (s.devices.render = [surround, USB]))).toEqual({
      kind: "windowsDefault",
      name: "surround name",
    });
  });

  it("never takes the cable as the default, and says so", () => {
    const cable = device("cable", { kind: "virtual", isDefault: true });
    expect(looked(null, (s) => (s.devices.render = [cable, USB]))).toEqual({
      kind: "defaultIsCable",
    });
  });
});
