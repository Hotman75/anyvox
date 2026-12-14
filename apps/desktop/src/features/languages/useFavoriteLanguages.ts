import { useCallback, useEffect, useState } from "react";
import { setFavoriteLanguages } from "../../ipc/settings";
import { favoritesFull, toggledFavorites } from "./menuGroups";

/** Error code (and text, under `errors.`) of a star refused for too many favorites. */
export const FAVORITES_FULL = "favorites_full";

const NONE: string[] = [];

/**
 * Favorite languages, from the engine's `saved` list. A star shows at once
 * (the change is sent behind it); should the engine refuse it, the saved
 * list comes back and `onError` tells why. A star past `MAX_FAVORITES` is
 * refused here, with its own code (`FAVORITES_FULL`), and nothing is sent.
 */
export function useFavoriteLanguages(
  saved: string[] | undefined,
  onError: (e: unknown) => void,
) {
  const engine = saved ?? NONE;
  const [shown, setShown] = useState<string[] | null>(null);
  const key = engine.join("\n");

  // The engine's list changed: it now tells what to show.
  useEffect(() => setShown(null), [key]);

  const favorites = shown ?? engine;
  const toggle = useCallback(
    (code: string) => {
      if (favoritesFull(favorites, code)) {
        onError(FAVORITES_FULL);
        return;
      }
      const next = toggledFavorites(favorites, code);
      setShown(next);
      Promise.resolve(setFavoriteLanguages(next)).catch((e: unknown) => {
        setShown(null);
        onError(e);
      });
    },
    [favorites, onError],
  );
  return { favorites, toggle };
}
