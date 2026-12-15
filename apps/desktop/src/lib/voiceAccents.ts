// Regional variants ("accents") of the voices made for one language, read
// from the codes the service gives (`fr-CA`): none is named here.
import { languageName } from "./languages";
import { speaksLanguage } from "./voiceLanguage";
import type { VoiceEntry } from "./voices";

/** Filter that keeps every accent. */
export const ANY_ACCENT = "";

export interface Accent {
  code: string;
  label: string;
}

/**
 * Accents found among `entries` for `language`, named in `uiLanguage` and
 * sorted. None before the language is chosen; the chosen voice may be of
 * another language, which is no accent of this one.
 */
export function accentsOf(
  entries: readonly VoiceEntry[],
  language: string | null,
  uiLanguage: string,
): Accent[] {
  if (language === null) return [];
  const codes = new Set<string>();
  for (const { voice } of entries) if (voice.languageCode) codes.add(voice.languageCode);
  const collator = new Intl.Collator(uiLanguage);
  return [...codes]
    .filter((code) => speaksLanguage(code, language))
    .map((code) => ({ code, label: languageName(code, uiLanguage) }))
    .sort((a, b) => collator.compare(a.label, b.label));
}

/** Entries of `accent`, in the same order. */
export const withAccent = (entries: readonly VoiceEntry[], accent: string): VoiceEntry[] =>
  entries.filter((e) => accent === ANY_ACCENT || e.voice.languageCode === accent);
