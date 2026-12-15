import { describe, expect, it } from "vitest";
import { voice } from "../test/voices";
import { accentsOf, ANY_ACCENT, withAccent } from "./voiceAccents";
import { voiceEntries } from "./voices";

const entries = voiceEntries(
  [
    voice("a", { languageCode: "fr-FR" }),
    voice("b", { languageCode: "fr-CA" }),
    voice("c", { languageCode: "fr-CA" }),
    voice("d", { languageCode: "en-US" }),
    voice("e"),
  ],
  "en",
);

describe("accentsOf", () => {
  it("names each variant of the language once, in the interface language", () => {
    expect(accentsOf(entries, "fr", "en").map((a) => a.code)).toEqual(["fr-CA", "fr-FR"]);
    expect(accentsOf(entries, "fr", "fr").map((a) => a.label)).toEqual([
      "Français (France)",
      "Français canadien",
    ]);
  });

  it("has none before the language is chosen, nor for a language without voices", () => {
    expect(accentsOf(entries, null, "en")).toEqual([]);
    expect(accentsOf(entries, "da", "en")).toEqual([]);
  });
});

it("keeps the voices of an accent", () => {
  expect(withAccent(entries, "fr-CA").map((e) => e.voice.name)).toEqual(["b", "c"]);
  expect(withAccent(entries, ANY_ACCENT)).toHaveLength(5);
});
