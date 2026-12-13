import { describe, expect, it } from "vitest";
import type { LanguageCatalog } from "../../lib/languageCatalog";
import { suggestMyLanguage, suggestTheirLanguage } from "./suggestLanguages";

// A small catalog of the test's own, so the tests do not hang on the data file.
const catalog: LanguageCatalog = {
  retrieved: "2026-12-01",
  languages: ["en", "fr", "pt-BR", "no", "de"],
  aliases: { nb: "no" },
  regions: {},
};

describe("suggestMyLanguage", () => {
  it("takes the language of a regional Windows tag", () => {
    expect(suggestMyLanguage(["fr-FR"], catalog)).toBe("fr");
  });

  it("keeps a supported regional variant as is", () => {
    expect(suggestMyLanguage(["pt-BR"], catalog)).toBe("pt-BR");
  });

  it("falls back on a variant of the same language", () => {
    expect(suggestMyLanguage(["pt-PT"], catalog)).toBe("pt-BR");
  });

  it("resolves aliases", () => {
    expect(suggestMyLanguage(["nb-NO"], catalog)).toBe("no");
  });

  it("goes down the list of preferred languages", () => {
    expect(suggestMyLanguage(["xx-YY", "de-AT"], catalog)).toBe("de");
  });

  it("suggests nothing when the service offers none of them", () => {
    expect(suggestMyLanguage(["xx"], catalog)).toBeNull();
    expect(suggestMyLanguage([], catalog)).toBeNull();
  });
});

describe("suggestTheirLanguage", () => {
  it("takes the most recent language other than mine", () => {
    expect(suggestTheirLanguage(["fr", "de", "en"], "fr", catalog)).toBe("de");
  });

  it("never suggests my language, even through an alias", () => {
    expect(suggestTheirLanguage(["nb"], "no", catalog)).toBeNull();
  });

  it("suggests nothing without recent languages", () => {
    expect(suggestTheirLanguage([], "fr", catalog)).toBeNull();
  });
});
