import { describe, expect, it } from "vitest";
import { scopeWith, translates } from "./callScope";

describe("callScope", () => {
  it("tells which sides a scope translates", () => {
    expect(translates("both", "mine")).toBe(true);
    expect(translates("both", "theirs")).toBe(true);
    expect(translates("mine", "theirs")).toBe(false);
    expect(translates("other", "mine")).toBe(false);
  });

  it("switches one side, never both off", () => {
    expect(scopeWith("both", "theirs", false)).toBe("mine");
    expect(scopeWith("both", "mine", false)).toBe("other");
    expect(scopeWith("mine", "theirs", true)).toBe("both");
    expect(scopeWith("other", "mine", true)).toBe("both");
    expect(scopeWith("mine", "mine", false)).toBeNull();
    expect(scopeWith("other", "theirs", false)).toBeNull();
  });
});
