import { describe, expect, it } from "vitest";
import {
  languageName,
  languageNameInSentence,
  languageOptions,
  optionFor,
  searchLanguages,
  supportedCode,
} from "./languages";

describe("languages", () => {
  it("come from the data file, aliases resolved", () => {
    expect(supportedCode("fr")).toBe("fr");
    expect(supportedCode("nb")).toBe("no");
    expect(supportedCode("tlh")).toBeNull();
  });

  it("are searched without case or accents", () => {
    const options = languageOptions("fr");
    const found = searchLanguages(options, "espa").map((o) => o.code);
    expect(found).toContain("es");
    expect(searchLanguages(options, "FRAN").map((o) => o.code)).toContain("fr");
  });

  it("show a saved alias as its supported language, and keep unknown codes", () => {
    const options = languageOptions("en");
    expect(optionFor(options, "nb", "en")).toBe(options.find((o) => o.code === "no"));
    expect(optionFor(options, "tlh", "en")).toMatchObject({ code: "tlh", badge: "TLH" });
  });

  it("are named inside a sentence as the system writes them", () => {
    expect(languageNameInSentence("en", "fr")).toBe("anglais");
    expect(languageNameInSentence("en", "en")).toBe("English");
    expect(languageName("en", "fr")).toBe("Anglais");
    expect(languageNameInSentence("!!", "fr")).toBe("!!");
  });
});
