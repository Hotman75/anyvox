import { describe, expect, it } from "vitest";
import { voice, VOICES } from "../test/voices";
import {
  ANY_GENDER,
  chosenFirst,
  chosenLabel,
  gendersOf,
  isNotListed,
  namedGender,
  searchVoices,
  voiceDetails,
  voiceEntries,
} from "./voices";

const entries = voiceEntries(VOICES, "en");
const names = (query: string, gender = ANY_GENDER) =>
  searchVoices(entries, query, gender).map((e) => e.voice.name);

describe("voices", () => {
  it("are sorted by the name shown", () => {
    expect(entries.map((e) => e.label)).toEqual(["Bob", "test-ana", "Zoé"]);
  });

  it("are found by name, description, accent or language, accents and case ignored", () => {
    expect(names("ZOE")).toEqual(["test-zoe"]);
    expect(names("warm calm")).toEqual(["test-zoe"]);
    expect(names("scot")).toEqual(["test-bob"]);
    expect(names("spanish")).toEqual(["test-ana"]);
    expect(names("  ")).toHaveLength(3);
    expect(names("nobody")).toEqual([]);
  });

  it("are filtered by gender, whatever its case", () => {
    expect(names("", "female")).toEqual(["test-ana", "test-zoe"]);
    expect(names("calm", "male")).toEqual([]);
  });

  it("give the genders found, the named ones first, unknown ones as received", () => {
    const list = [...VOICES, voice("x", { gender: "Androgynous" }), voice("y")];
    expect(gendersOf(voiceEntries(list, "en"))).toEqual(["female", "male", "androgynous"]);
    expect(namedGender("male")).toBe("male");
    expect(namedGender("androgynous")).toBeNull();
  });

  it("are described with what the service says", () => {
    const details = Object.fromEntries(
      entries.map((e) => [e.voice.name, voiceDetails(e, "G", "en")]),
    );
    expect(details).toEqual({
      "test-zoe": "G · Calm and warm",
      "test-bob": "G · Scottish · low",
      "test-ana": "G · Spanish",
    });
    const [bare] = voiceEntries([voice("x")], "en");
    expect(voiceDetails(bare!, null, "en")).toBe("");
  });

  it("put the chosen one first, the others in their order", () => {
    const first = (chosen: string | null) => chosenFirst(entries, chosen).map((e) => e.label);
    expect(first("test-zoe")).toEqual(["Zoé", "Bob", "test-ana"]);
    expect(first("gone")).toEqual(["Bob", "test-ana", "Zoé"]);
    expect(first(null)).toEqual(["Bob", "test-ana", "Zoé"]);
  });

  it("are told missing only once the list is loaded", () => {
    expect(isNotListed(VOICES, "gone")).toBe(true);
    expect(isNotListed(VOICES, "test-zoe")).toBe(false);
    expect(isNotListed(null, "gone")).toBe(false);
  });

  it("show the chosen voice by its own name when it is not in the list", () => {
    expect(chosenLabel(VOICES, "test-zoe")).toBe("Zoé");
    expect(chosenLabel(VOICES, "gone")).toBe("gone");
    expect(chosenLabel(null, "test-zoe")).toBe("test-zoe");
  });
});
