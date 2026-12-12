import { describe, expect, it } from "vitest";
import { flagUrl, languageRegion } from "./flags";
import { EMBEDDED_CATALOG, type LanguageCatalog } from "./languageCatalog";

const catalog: LanguageCatalog = {
  retrieved: "2026-12-12",
  languages: ["en", "fr", "pt-BR", "zh-Hans", "zh-Hant", "eo"],
  aliases: {},
  regions: { en: "US", fr: "FR", "zh-Hans": "CN", "zh-Hant": "TW" },
};

describe("flags", () => {
  it("come from the catalog's default country", () => {
    expect(languageRegion("en", catalog, [])).toBe("US");
    expect(languageRegion("fr", catalog, ["de-DE"])).toBe("FR");
  });

  it("prefer the user's country when they speak the language", () => {
    expect(languageRegion("en", catalog, ["en-GB"])).toBe("GB");
    expect(languageRegion("fr", catalog, ["en-US", "fr-CA"])).toBe("CA");
    expect(languageRegion("zh-Hant", catalog, ["zh-HK"])).toBe("HK");
    // Same language, other script: the default stays.
    expect(languageRegion("zh-Hans", catalog, ["zh-TW"])).toBe("CN");
    // A region without a flag (Latin America) is not used.
    expect(languageRegion("en", catalog, ["en-150"])).toBe("US");
  });

  it("keep a code's own country", () => {
    expect(languageRegion("pt-BR", catalog, ["pt-PT"])).toBe("BR");
    expect(languageRegion("es-MX", catalog, [])).toBe("MX");
  });

  it("have no country for a language without one", () => {
    expect(languageRegion("eo", catalog, [])).toBeNull();
    expect(languageRegion("!!", catalog, ["fr-FR"])).toBeNull();
  });

  it("are local files for every default country of the shipped data", () => {
    for (const region of Object.values(EMBEDDED_CATALOG.regions)) {
      expect(flagUrl(region), region).toEqual(expect.any(String));
    }
    expect(flagUrl("fr")).toBeNull();
    expect(flagUrl("419")).toBeNull();
    expect(flagUrl("ZZ")).toBeNull();
  });
});
