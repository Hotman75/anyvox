import { setFavoriteVoices } from "../../ipc/settings";
import { favoriteVoicesFull, toggledVoices } from "../../lib/favoriteVoices";
import { type FavoriteRules, useFavorites } from "../favorites/useFavorites";

const RULES: FavoriteRules = {
  toggled: toggledVoices,
  full: favoriteVoicesFull,
  fullCode: "favorite_voices_full",
  save: (names) => setFavoriteVoices(names),
};

/** Favorite voices, from the engine's `saved` list (see `useFavorites`). */
export const useFavoriteVoices = (saved: string[], onError: (e: unknown) => void) =>
  useFavorites(saved, RULES, onError);

export type FavoriteVoices = ReturnType<typeof useFavoriteVoices>;
