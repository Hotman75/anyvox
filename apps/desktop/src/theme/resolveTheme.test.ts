import { describe, expect, it } from "vitest";
import { isLight } from "./resolveTheme";

describe("theme", () => {
  it("follows Windows unless forced", () => {
    expect(isLight("system", true)).toBe(true);
    expect(isLight("system", false)).toBe(false);
    expect(isLight("light", false)).toBe(true);
    expect(isLight("dark", true)).toBe(false);
  });
});
