import { describe, expect, it } from "vitest";
import type { LanguageOption } from "../../lib/languages";
import {
  favoritesFull,
  isFavorite,
  MAX_FAVORITES,
  MAX_RECENT,
  menuGroups,
  optionsOf,
  toggledFavorites,
} from "./menuGroups";

const opt = (code: string): LanguageOption => ({ code, badge: code.toUpperCase(), name: code, region: null });
const OPTIONS = ["de", "en", "es", "fr", "it", "ja", "pt", "ru"].map(opt);
const codes = (list: LanguageOption[]) => list.map((o) => o.code);

describe("menuGroups", () => {
  it("lists the favorites first, in their order, then the other recent ones", () => {
    const groups = menuGroups(OPTIONS, ["ja", "fr"], ["fr", "en", "ja", "de"]);
    expect(codes(groups.favorites)).toEqual(["ja", "fr"]);
    expect(codes(groups.recent)).toEqual(["en", "de"]);
  });

  it("keeps at most the most recent languages left", () => {
    const groups = menuGroups(OPTIONS, ["de"], ["de", "en", "es", "fr", "it", "ja", "pt", "ru"]);
    expect(groups.recent).toHaveLength(MAX_RECENT);
    expect(codes(groups.recent)).toEqual(["en", "es", "fr", "it", "ja"]);
  });

  it("leaves out unknown codes and lists each language once", () => {
    expect(codes(optionsOf(["xx", "fr", "fr"], OPTIONS))).toEqual(["fr"]);
  });
});

describe("favorites", () => {
  it("adds a language at the end, and takes it out again", () => {
    expect(toggledFavorites(["fr"], "ja")).toEqual(["fr", "ja"]);
    expect(toggledFavorites(["fr", "ja"], "fr")).toEqual(["ja"]);
  });

  it("tells whether a language is a favorite", () => {
    expect(isFavorite(["fr"], "fr")).toBe(true);
    expect(isFavorite(["fr"], "en")).toBe(false);
  });

  it("refuses a star past the most favorites kept, never an unstar", () => {
    const full = Array.from({ length: MAX_FAVORITES }, (_, i) => `l${i}`);
    expect(favoritesFull(full, "ja")).toBe(true);
    expect(favoritesFull(full, "l3")).toBe(false);
    expect(favoritesFull(full.slice(1), "ja")).toBe(false);
  });
});
