import { type LanguageOption, supportedCode } from "../../lib/languages";

/** Most recent languages listed. */
export const MAX_RECENT = 5;

/** Most favorite languages kept (the engine cuts the list there too). */
export const MAX_FAVORITES = 50;

/** Supported code a saved code stands for (an alias gives its language). */
export const canonicalCode = (code: string) => supportedCode(code) ?? code;

/** The options of `codes`, in their order, each once; unknown codes are left out. */
export function optionsOf(codes: string[], options: LanguageOption[]): LanguageOption[] {
  return codes
    .map(canonicalCode)
    .filter((code, i, all) => all.indexOf(code) === i)
    .map((code) => options.find((o) => o.code === code))
    .filter((o): o is LanguageOption => o !== undefined);
}

/** Groups listed above "All languages" when nothing is searched. */
export interface MenuGroups {
  favorites: LanguageOption[];
  /** Recent languages that are not favorites, most recent first. */
  recent: LanguageOption[];
}

/**
 * Favorites first, then the recent languages left (at most `MAX_RECENT`):
 * a favorite is never listed again among the recent ones.
 */
export function menuGroups(
  options: LanguageOption[],
  favorites: string[],
  recent: string[],
): MenuGroups {
  const favoriteOptions = optionsOf(favorites, options);
  const recentOptions = optionsOf(recent, options)
    .filter((o) => !favoriteOptions.includes(o))
    .slice(0, MAX_RECENT);
  return { favorites: favoriteOptions, recent: recentOptions };
}

/** Whether `code` is among the saved `favorites` (aliases included). */
export function isFavorite(favorites: string[], code: string): boolean {
  return favorites.some((c) => canonicalCode(c) === code);
}

/** `favorites` with `code` added at the end, or taken out if it was there. */
export function toggledFavorites(favorites: string[], code: string): string[] {
  return isFavorite(favorites, code)
    ? favorites.filter((c) => canonicalCode(c) !== code)
    : [...favorites, code];
}

/** Whether starring `code` would go past `MAX_FAVORITES` (unstarring never does). */
export function favoritesFull(favorites: string[], code: string): boolean {
  return !isFavorite(favorites, code) && favorites.length >= MAX_FAVORITES;
}
