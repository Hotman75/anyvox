import { describe, expect, it } from "vitest";
import { cableId, outputChoice, outputFor } from "./speakOutputChoice";

describe("speakOutputChoice", () => {
  it("finds the cable's device only when it is installed", () => {
    expect(cableId({ status: "missing" })).toBeNull();
    expect(
      cableId({ status: "ready", renderDevice: "cable-in", isDefaultMicrophone: false }),
    ).toBe("cable-in");
  });

  it("reads the cable as the device of the virtual cable", () => {
    expect(outputChoice({ kind: "file" }, "cable-in")).toBe("file");
    expect(outputChoice({ kind: "device", deviceId: "cable-in" }, "cable-in")).toBe("cable");
    expect(outputChoice({ kind: "device", deviceId: null }, "cable-in")).toBe("device");
    expect(outputChoice({ kind: "device", deviceId: "cable-in" }, null)).toBe("device");
  });

  it("sends the cable's device, the Windows default or the file", () => {
    expect(outputFor("cable", "cable-in")).toEqual({ kind: "device", deviceId: "cable-in" });
    expect(outputFor("cable", null)).toBeNull();
    expect(outputFor("device", "cable-in")).toEqual({ kind: "device", deviceId: null });
    expect(outputFor("file", null)).toEqual({ kind: "file" });
  });
});
