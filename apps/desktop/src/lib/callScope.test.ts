import { describe, expect, it } from "vitest";
import { translates } from "./callScope";

describe("callScope", () => {
  it("tells which sides a scope translates", () => {
    expect(translates("both", "mine")).toBe(true);
    expect(translates("both", "theirs")).toBe(true);
    expect(translates("mine", "theirs")).toBe(false);
    expect(translates("other", "mine")).toBe(false);
  });
});
