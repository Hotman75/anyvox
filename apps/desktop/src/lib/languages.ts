// Languages offered by the service come from the dated catalog (data file,
// or its latest published version served by the shell), never from code.
// Their names come from the system (Intl), in the UI language, so a language
// added to the catalog shows without any update.
import { currentCatalog } from "../state/languageCatalog";
import { languageRegion } from "./flags";
import { EMBEDDED_CATALOG, type LanguageCatalog } from "./languageCatalog";

/** Codes of the languages in the shipped data file, in file order. */
export const SUPPORTED_LANGUAGES: readonly string[] = EMBEDDED_CATALOG.languages;

/** Canonical code for `code` (aliases resolved), if the service offers it. */
export function supportedCode(code: string, catalog: LanguageCatalog = currentCatalog()): string | null {
  const canonical = catalog.aliases[code] ?? code;
  return catalog.languages.includes(canonical) ? canonical : null;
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
  /** Country whose flag stands for the language; `null` shows a globe. */
  region: string | null;
}

/** Option for `code`, as is (no alias resolved). */
function option(code: string, uiLanguage: string, catalog: LanguageCatalog): LanguageOption {
  return {
    code,
    badge: languageBadge(code),
    name: languageName(code, uiLanguage),
    region: languageRegion(code, catalog),
  };
}

/** Every supported language, sorted by name in `uiLanguage`. */
export function languageOptions(
  uiLanguage: string,
  catalog: LanguageCatalog = currentCatalog(),
): LanguageOption[] {
  const collator = new Intl.Collator(uiLanguage);
  return catalog.languages
    .map((code) => option(code, uiLanguage, catalog))
    .sort((a, b) => collator.compare(a.name, b.name));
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
  const catalog = currentCatalog();
  const canonical = supportedCode(code, catalog) ?? code;
  return options.find((o) => o.code === canonical) ?? option(canonical, uiLanguage, catalog);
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
