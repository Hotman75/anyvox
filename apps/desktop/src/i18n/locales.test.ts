import { describe, expect, it } from "vitest";
import en from "./locales/en.json";
import fr from "./locales/fr.json";

/** Dotted paths of every text of a locale. */
function paths(value: unknown, prefix = ""): string[] {
  if (typeof value !== "object" || value === null) return [prefix];
  return Object.entries(value).flatMap(([k, v]) => paths(v, prefix ? `${prefix}.${k}` : k));
}

describe("locales", () => {
  it("have the same keys in English and French", () => {
    const a = paths(en).sort();
    const b = paths(fr).sort();
    expect(a.filter((k) => !b.includes(k))).toEqual([]);
    expect(b.filter((k) => !a.includes(k))).toEqual([]);
  });

  it("have a text for the new engine error codes", () => {
    for (const code of ["locked_while_live", "recording_full", "recording_unavailable"]) {
      expect(en.errors).toHaveProperty(code);
      expect(fr.errors).toHaveProperty(code);
    }
  });
});
