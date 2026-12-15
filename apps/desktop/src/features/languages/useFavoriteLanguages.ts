import { setFavoriteLanguages } from "../../ipc/settings";
import { type FavoriteRules, useFavorites } from "../favorites/useFavorites";
import { favoritesFull, toggledFavorites } from "./menuGroups";

/** Error code (and text, under `errors.`) of a star refused for too many favorites. */
export const FAVORITES_FULL = "favorites_full";

const RULES: FavoriteRules = {
  toggled: toggledFavorites,
  full: favoritesFull,
  fullCode: FAVORITES_FULL,
  save: (codes) => setFavoriteLanguages(codes),
};

/** Favorite languages, from the engine's `saved` list (see `useFavorites`). */
export const useFavoriteLanguages = (
  saved: string[] | undefined,
  onError: (e: unknown) => void,
) => useFavorites(saved, RULES, onError);
