import { describe, expect, it } from "vitest";
import { voice } from "../test/voices";
import { speaksLanguage, voicesFor } from "./voiceLanguage";

describe("speaksLanguage", () => {
  it("accepts every country of a language without one", () => {
    expect(speaksLanguage("fr-FR", "fr")).toBe(true);
    expect(speaksLanguage("fr-CA", "fr")).toBe(true);
    expect(speaksLanguage("es-419", "es")).toBe(true);
    expect(speaksLanguage("ar-001", "ar")).toBe(true);
    expect(speaksLanguage("sr-Latn-RS", "sr")).toBe(true);
    expect(speaksLanguage("en-US", "fr")).toBe(false);
  });

  it("keeps the country or the script the language names", () => {
    expect(speaksLanguage("pt-BR", "pt-BR")).toBe(true);
    expect(speaksLanguage("pt-PT", "pt-BR")).toBe(false);
    expect(speaksLanguage("zh-CN", "zh-Hans")).toBe(true);
    expect(speaksLanguage("zh-CN", "zh-Hant")).toBe(false);
    expect(speaksLanguage("yue-HK", "zh-Hant")).toBe(false);
  });

  it("follows the aliases of the catalog", () => {
    expect(speaksLanguage("nb-NO", "no")).toBe(true);
    expect(speaksLanguage("nb-NO", "nb")).toBe(true);
  });

  it("compares as they are the codes the system refuses", () => {
    expect(speaksLanguage("not a code", "fr")).toBe(false);
  });
});

describe("voicesFor", () => {
  const list = [
    voice("paris", { languageCode: "fr-FR" }),
    voice("boston", { languageCode: "en-US" }),
    voice("quebec", { languageCode: "fr-CA" }),
  ];
  const names = (language: string | null, chosen: string | null = null, voices = list) =>
    voicesFor(voices, language, chosen).voices.map((v) => v.name);

  it("keeps the voices of the language", () => {
    expect(names("fr")).toEqual(["paris", "quebec"]);
    expect(names("en")).toEqual(["boston"]);
  });

  it("keeps the chosen voice and those of an unknown language", () => {
    expect(names("fr", "boston")).toEqual(["paris", "boston", "quebec"]);
    expect(names("en", null, [...list, voice("x")])).toEqual(["boston", "x"]);
  });

  it("offers every voice, and tells it, when none is made for the language", () => {
    expect(voicesFor(list, "da", "paris")).toEqual({ voices: list, otherLanguages: true });
  });

  it("offers every voice before the languages are chosen", () => {
    expect(voicesFor(list, null, null)).toEqual({ voices: list, otherLanguages: false });
    expect(voicesFor([], "fr", null)).toEqual({ voices: [], otherLanguages: false });
  });
});
