import { describe, expect, it } from "vitest";
import { snapshot } from "../../test/snapshot";
import { keySwitchBusy } from "./keySwitchBusy";

describe("keySwitchBusy", () => {
  it("is free when translation is off", () => {
    expect(keySwitchBusy(snapshot())).toBe(false);
  });

  it("is busy while translating or trying the voice", () => {
    expect(keySwitchBusy(snapshot((s) => (s.translationEnabled = true)))).toBe(true);
    expect(keySwitchBusy(snapshot((s) => (s.mode = "tryVoice")))).toBe(true);
  });

  it("is free while the translation is blocked", () => {
    for (const blockCause of ["keyRejected", "quota"] as const) {
      const s = snapshot((s) => {
        s.translationEnabled = true;
        s.outbound.state = { name: "blocked", blockCause };
      });
      expect(keySwitchBusy(s)).toBe(false);
    }
  });
});
