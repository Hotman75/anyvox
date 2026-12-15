// The user's favorite voices: names, in the order they were starred.
import type { VoiceEntry } from "./voices";

/** Most favorite voices kept (the engine cuts the list there too). */
export const MAX_FAVORITE_VOICES = 50;

/** `favorites` with `name` added at the end, or taken out if it was there. */
export const toggledVoices = (favorites: string[], name: string): string[] =>
  favorites.includes(name) ? favorites.filter((n) => n !== name) : [...favorites, name];

/** Whether starring `name` would go past the most kept (unstarring never does). */
export const favoriteVoicesFull = (favorites: string[], name: string): boolean =>
  !favorites.includes(name) && favorites.length >= MAX_FAVORITE_VOICES;

/** The favorites found in `entries`, in the user's order. */
export function favoriteEntries(
  entries: readonly VoiceEntry[],
  favorites: readonly string[],
): VoiceEntry[] {
  const byName = new Map(entries.map((entry) => [entry.voice.name, entry]));
  return favorites.flatMap((name) => byName.get(name) ?? []);
}
