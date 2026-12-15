import { describe, expect, it } from "vitest";
import en from "./locales/en.json";
import fr from "./locales/fr.json";

/** Sources of the interface (tests aside): where a text must be asked for. */
const sources = Object.values(
  import.meta.glob<string>(["../**/*.{ts,tsx}", "!../**/*.test.{ts,tsx}"], {
    query: "?raw",
    import: "default",
    eager: true,
  }),
).join("\n");

/**
 * Sections the Rust shell reads itself (tray menu, start-up failure,
 * spending notification).
 */
const SHELL_SECTIONS = ["tray.", "startup.", "spendingNotice."];

/**
 * Texts no longer asked for, kept until their removal is decided: the
 * session states, unused since the start bar and the bubble say them in
 * their own words.
 */
const KNOWN_UNUSED = ["states."];

/** i18next plural forms, asked for under the bare key. */
const PLURAL = /_(zero|one|two|few|many|other)$/;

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

  it("have no text the interface never asks for", () => {
    // Keys built at run time: `prefix.${…}` in a template, or a prefix
    // handed over as a plain string (e.g. the key guides).
    const dynamic = [...sources.matchAll(/`([A-Za-z][\w.]*)\.\$\{/g)].map((m) => `${m[1]}.`);
    const literals = new Set([...sources.matchAll(/["'`]([A-Za-z][\w.]*)["'`]/g)].map((m) => m[1]));
    const used = (key: string) => {
      const bare = key.replace(PLURAL, "");
      if (literals.has(bare)) return true;
      if ([...SHELL_SECTIONS, ...dynamic].some((p) => bare.startsWith(p))) return true;
      // A prefix of two parts or more handed over as a string.
      const parts = bare.split(".");
      for (let n = 2; n < parts.length; n++) {
        if (literals.has(parts.slice(0, n).join("."))) return true;
      }
      return false;
    };
    const unused = paths(en).filter((k) => !used(k) && !KNOWN_UNUSED.some((p) => k.startsWith(p)));
    expect(unused).toEqual([]);
  });

  it("have a text for the new engine error codes", () => {
    for (const code of [
      "locked_while_live",
      "idle_stopped",
      "recording_full",
      "recording_unavailable",
      "recording_pending",
      "recording_invalid_name",
    ]) {
      expect(en.errors).toHaveProperty(code);
      expect(fr.errors).toHaveProperty(code);
    }
  });
});
