// Languages offered by the service come from the dated data file, never
// from code. Their names come from the system (Intl), in the UI language.
import data from "../../../../data/languages.json";

/** Codes of the languages the service translates, in file order. */
export const SUPPORTED_LANGUAGES: readonly string[] = data.languages;

const ALIASES: Readonly<Record<string, string>> = data.aliases;

/** Canonical code for `code` (aliases resolved), if the service offers it. */
export function supportedCode(code: string): string | null {
  const canonical = ALIASES[code] ?? code;
  return SUPPORTED_LANGUAGES.includes(canonical) ? canonical : null;
}

/** Short badge for a code: its primary subtag in capitals (`pt-BR` gives `PT`). */
export function languageBadge(code: string): string {
  return (code.split("-")[0] ?? code).toUpperCase();
}

const namers = new Map<string, Intl.DisplayNames>();

/** Name of `code` in `uiLanguage`, as Intl gives it; the code itself if unknown. */
function systemName(code: string, uiLanguage: string): string {
  try {
    let namer = namers.get(uiLanguage);
    if (!namer) {
      namer = new Intl.DisplayNames([uiLanguage], { type: "language", fallback: "code" });
      namers.set(uiLanguage, namer);
    }
    return namer.of(code) ?? code;
  } catch {
    // An interface language or a code Intl refuses.
    return code;
  }
}

/** Name of `code` in `uiLanguage`, capitalised; the code itself if unknown. */
export function languageName(code: string, uiLanguage: string): string {
  const name = systemName(code, uiLanguage);
  return name.charAt(0).toLocaleUpperCase(uiLanguage) + name.slice(1);
}

/**
 * Name of `code` inside a sentence of `uiLanguage`, cased as the system
 * writes it there ("en anglais", "in English"); the code itself if unknown.
 */
export function languageNameInSentence(code: string, uiLanguage: string): string {
  return systemName(code, uiLanguage);
}

export interface LanguageOption {
  code: string;
  badge: string;
  name: string;
}

/** Every supported language, sorted by name in `uiLanguage`. */
export function languageOptions(uiLanguage: string): LanguageOption[] {
  const collator = new Intl.Collator(uiLanguage);
  return SUPPORTED_LANGUAGES.map((code) => ({
    code,
    badge: languageBadge(code),
    name: languageName(code, uiLanguage),
  })).sort((a, b) => collator.compare(a.name, b.name));
}

/**
 * Option shown for a saved `code`: aliases resolve to their supported code
 * (`nb` shows as `no`); a code the service does not list is still shown,
 * by its own name, rather than dropped.
 */
export function optionFor(
  options: LanguageOption[],
  code: string,
  uiLanguage: string,
): LanguageOption {
  const canonical = supportedCode(code) ?? code;
  return (
    options.find((o) => o.code === canonical) ?? {
      code: canonical,
      badge: languageBadge(canonical),
      name: languageName(canonical, uiLanguage),
    }
  );
}

/** Folds case and accents, for searching names. */
export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
}

/** Options whose name or code matches `query` (case and accents ignored). */
export function searchLanguages(options: LanguageOption[], query: string): LanguageOption[] {
  const q = fold(query.trim());
  if (!q) return options;
  return options.filter((o) => fold(o.name).includes(q) || o.code.toLowerCase().startsWith(q));
}
