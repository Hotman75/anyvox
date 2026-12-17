import { describe, expect, it } from "vitest";
import type { Snapshot } from "../ipc/types";
import { CALL_BOTH, LISTEN_ONLY } from "../test/assembly";
import { snapshot } from "../test/snapshot";
import { untranslatedView } from "./untranslated";

const swapped = { mine: "en", theirs: "fr" };

const listening = (change: (s: Snapshot) => void = () => {}) =>
  snapshot((s) => {
    s.mode = "listen";
    s.assembly = LISTEN_ONLY;
    s.translationEnabled = true;
    s.inbound.untranslated = true;
    change(s);
  });

const calling = (change: (s: Snapshot) => void) =>
  snapshot((s) => {
    s.assembly = { ...CALL_BOTH, listen: { app: "meet", voiceOver: true } };
    s.translationEnabled = true;
    change(s);
  });

describe("untranslatedView", () => {
  it("says the sound listened to seems to be in my language already", () => {
    expect(untranslatedView(listening())).toEqual({
      ways: [{ direction: "inbound", language: "fr" }],
      swapped,
    });
  });

  it("says nothing when off, translated, or with one language on both sides", () => {
    expect(untranslatedView(listening((s) => void (s.translationEnabled = false)))).toBeNull();
    expect(untranslatedView(listening((s) => void (s.inbound.untranslated = false)))).toBeNull();
    expect(
      untranslatedView(listening((s) => void (s.settings.languages = { mine: "fr", theirs: "fr" }))),
    ).toBeNull();
  });

  it("offers to swap in a call only when neither way is translated", () => {
    expect(untranslatedView(calling((s) => void (s.inbound.untranslated = true)))).toEqual({
      ways: [{ direction: "inbound", language: "fr" }],
      swapped: null,
    });
    expect(
      untranslatedView(
        calling((s) => {
          s.inbound.untranslated = true;
          s.outbound.untranslated = true;
        }),
      ),
    ).toEqual({
      ways: [
        { direction: "outbound", language: "en" },
        { direction: "inbound", language: "fr" },
      ],
      swapped,
    });
  });
});
