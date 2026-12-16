import { describe, expect, it } from "vitest";
import en from "./locales/en.json";
import fr from "./locales/fr.json";
import coreErrors from "../../../../crates/anyvox-core/src/error.rs?raw";
import shellErrors from "../../src-tauri/src/error.rs?raw";
import cableErrors from "../../src-tauri/src/cable_setup/error.rs?raw";
import updateErrors from "../../src-tauri/src/updates/error.rs?raw";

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

/** Components of the interface, by file: none may carry a text of its own. */
const components = import.meta.glob<string>(["../**/*.tsx", "!../**/*.test.tsx"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Text of a locale at a dotted path. */
function textAt(locale: unknown, path: string): string {
  return String(path.split(".").reduce((o, k) => (o as Record<string, unknown>)[k], locale));
}

/** Variables and tags of a text, sorted: `{{count}}`, `<site>`, `</site>`. */
const slots = (text: string) =>
  [...new Set(text.match(/\{\{\s*\w+[^}]*\}\}|<\/?\w+\s*\/?>/g) ?? [])].sort();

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

  it("have the same variables and tags in English and French", () => {
    const different = paths(en).filter(
      (k) => slots(textAt(en, k)).join() !== slots(textAt(fr, k)).join(),
    );
    expect(different).toEqual([]);
  });

  it("have no empty text", () => {
    const empty = (locale: unknown) => paths(locale).filter((k) => !textAt(locale, k).trim());
    expect([...empty(en), ...empty(fr)]).toEqual([]);
  });

  it("hold every text of the components", () => {
    const found = Object.entries(components).flatMap(([file, source]) => {
      const code = source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|\s)\/\/.*$/gm, "");
      // Between a tag and the next one, and in the attributes people read.
      const between = [...code.matchAll(/[\w"'}/]>\s*([A-Za-zÀ-ÿ][^<>{}=;()|&]*?)\s*<\/?[A-Za-z]/g)];
      const attributes = [
        ...code.matchAll(/\b(?:title|aria-label|placeholder|alt|label|hint)="([^"]*[A-Za-z][^"]*)"/g),
      ];
      return [...between, ...attributes].map((m) => m[1]).filter((t) => t !== "Anyvox").map((t) => `${file}: ${t}`);
    });
    expect(found).toEqual([]);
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

  it("have a text for every error code of the engine and the shell", () => {
    const codes = (source: string) =>
      [...source.matchAll(/=>\s*(?:\{\s*)?"([a-z_]+)"/g)].map((m) => m[1]);
    const all = [coreErrors, shellErrors, updateErrors, cableErrors].flatMap(codes);
    // The codes are read from the sources: fewer means they were not found.
    expect(codes(coreErrors).length).toBeGreaterThan(20);
    expect(codes(shellErrors).length).toBeGreaterThan(10);
    expect(codes(updateErrors)).toHaveLength(6);
    expect(codes(cableErrors)).toHaveLength(7);
    expect(all.filter((c) => !(c in en.errors))).toEqual([]);
    expect(all.filter((c) => !(c in fr.errors))).toEqual([]);
  });
});
