// Languages offered at first use: "my language" from the Windows language
// (the WebView's `navigator.languages` follow it), the other person's from
// the recent ones. Nothing is listed here: every code comes from the catalog.
import type { LanguageCatalog } from "../../lib/languageCatalog";
import { supportedCode } from "../../lib/languages";

const primary = (tag: string) => (tag.split("-")[0] ?? tag).toLowerCase();

/** Supported language closest to one BCP-47 tag (`fr-FR` gives `fr`). */
function closest(tag: string, catalog: LanguageCatalog): string | null {
  const exact = supportedCode(tag, catalog);
  if (exact) return exact;
  const base = primary(tag);
  if (!base) return null;
  return (
    supportedCode(base, catalog) ?? catalog.languages.find((code) => primary(code) === base) ?? null
  );
}

/**
 * "My language" suggested from the system's preferred languages, in order;
 * `null` when the service offers none of them.
 */
export function suggestMyLanguage(
  preferred: readonly string[],
  catalog: LanguageCatalog,
): string | null {
  for (const tag of preferred) {
    const code = tag ? closest(tag, catalog) : null;
    if (code) return code;
  }
  return null;
}

/**
 * The other person's language suggested from the recent ones: the most
 * recent that differs from `mine`, never `mine` itself; `null` if none.
 */
export function suggestTheirLanguage(
  recent: readonly string[],
  mine: string | null,
  catalog: LanguageCatalog,
): string | null {
  const own = mine ? (supportedCode(mine, catalog) ?? mine) : null;
  for (const code of recent) {
    const canonical = supportedCode(code, catalog);
    if (canonical && canonical !== own) return canonical;
  }
  return null;
}

/** The system's preferred languages, as the WebView reports them. */
export function systemLanguages(): readonly string[] {
  return navigator.languages.length > 0 ? navigator.languages : [navigator.language];
}
