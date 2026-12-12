// Country flag shown next to a language. Windows draws no flag emoji, so
// flags are local SVG files (country-flag-icons, MIT), one asset each,
// loaded only when shown. Which country goes with a language is data (the
// catalog's `regions`), never code.
import type { LanguageCatalog } from "./languageCatalog";

const FLAG_FILES = import.meta.glob<string>(
  "../../node_modules/country-flag-icons/3x2/[A-Z][A-Z].svg",
  { query: "?url", import: "default", eager: true },
);

/** Country code (`FR`) → URL of its flag. */
const FLAGS: ReadonlyMap<string, string> = new Map(
  Object.entries(FLAG_FILES).map(([path, url]) => [path.slice(-6, -4), url]),
);

const ALPHA2 = /^[A-Z]{2}$/;

/** URL of the flag of `region` (ISO 3166-1 alpha-2), or `null` if none. */
export function flagUrl(region: string): string | null {
  return ALPHA2.test(region) ? (FLAGS.get(region) ?? null) : null;
}

function locale(tag: string): Intl.Locale | null {
  try {
    return new Intl.Locale(tag);
  } catch {
    return null;
  }
}

/** The user's preferred locales, most preferred first. */
function systemLocales(): readonly string[] {
  if (typeof navigator === "undefined") return [];
  return navigator.languages?.length ? navigator.languages : [navigator.language];
}

/**
 * Country of the user's own locale for `code`, when they speak that
 * language: `fr-CA` for `fr`, `zh-HK` for `zh-Hant` (same script), but not
 * `zh-TW` for `zh-Hans`.
 */
function userRegion(code: string, userLocales: readonly string[]): string | null {
  const wanted = locale(code);
  if (!wanted) return null;
  for (const tag of userLocales) {
    const user = locale(tag);
    if (!user || user.language !== wanted.language || !user.region) continue;
    if (!ALPHA2.test(user.region)) continue;
    if (wanted.script && user.maximize().script !== wanted.script) continue;
    return user.region;
  }
  return null;
}

/**
 * Country whose flag stands for `code`: the code's own region (`pt-BR`),
 * else the user's country when their locale is in that language (`en-GB`),
 * else the catalog's default; `null` when there is none (a globe is shown).
 */
export function languageRegion(
  code: string,
  catalog: LanguageCatalog,
  userLocales: readonly string[] = systemLocales(),
): string | null {
  const own = locale(code)?.region;
  if (own && ALPHA2.test(own)) return own;
  return userRegion(code, userLocales) ?? catalog.regions[code] ?? null;
}
