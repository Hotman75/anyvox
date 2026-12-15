import { describe, expect, it } from "vitest";
import { formatUsd, isUnderOneCent, parseUsd } from "./money";

describe("money", () => {
  it("writes dollars as the language does", () => {
    expect(formatUsd(1_500_000, "en")).toBe("$1.50");
    expect(formatUsd(1_500_000, "fr").replace(/\s/g, " ")).toBe("1,50 $");
  });

  it("reads back what it writes", () => {
    for (const locale of ["en", "fr"]) {
      expect(parseUsd(formatUsd(1_234_560_000, locale))).toBe(1_234_560_000);
    }
  });

  it("reads a point or a comma, and takes empty or zero as none", () => {
    expect(parseUsd("0.29")).toBe(290_000);
    expect(parseUsd(" 10,5 ")).toBe(10_500_000);
    expect(parseUsd("")).toBeNull();
    expect(parseUsd("0,00")).toBeNull();
  });

  it("refuses what could be misread", () => {
    for (const text of ["1,000", "-1", "abc", "1.2.3", "1e3"]) {
      expect(parseUsd(text)).toBeUndefined();
    }
  });

  it("tells amounts too small to show", () => {
    expect(isUnderOneCent(0)).toBe(false);
    expect(isUnderOneCent(9_999)).toBe(true);
    expect(isUnderOneCent(10_000)).toBe(false);
  });
});
