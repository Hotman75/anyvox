import { describe, expect, it } from "vitest";
import { nextMode, nextScope, pairBadges, shownWay } from "./compactPair";

describe("compact pair", () => {
  it("follows the mode, and in a call who is translated", () => {
    expect(shownWay("inbound", "mine")).toBe("inbound");
    expect(shownWay("outbound", "other")).toBe("outbound");
    expect(shownWay(null, "other")).toBe("inbound");
    expect(shownWay(null, "mine")).toBe("outbound");
    expect(shownWay(null, "both")).toBeNull();
  });

  it("writes short codes, in full only for two variants of one language", () => {
    expect(pairBadges({ mine: "fr", theirs: "pt-BR" })).toEqual({ mine: "FR", theirs: "PT" });
    expect(pairBadges({ mine: "pt-PT", theirs: "pt-BR" })).toEqual({
      mine: "PT-PT",
      theirs: "PT-BR",
    });
    expect(pairBadges({ mine: "fr", theirs: "fr" })).toEqual({ mine: "FR", theirs: "FR" });
    expect(pairBadges({ mine: "fr" })).toEqual({ mine: "FR", theirs: undefined });
  });

  it("goes round the modes", () => {
    expect(nextMode("call")).toBe("listen");
    expect(nextMode("listen")).toBe("speak");
    expect(nextMode("speak")).toBe("call");
    expect(nextMode("tryVoice")).toBe("call");
  });

  it("goes round who is translated, within what Windows allows", () => {
    expect(nextScope("other", true)).toBe("mine");
    expect(nextScope("mine", true)).toBe("both");
    expect(nextScope("both", true)).toBe("other");
    expect(nextScope("both", false)).toBe("mine");
    expect(nextScope("mine", false)).toBeNull();
  });
});
