import { useCallback, useEffect, useRef, useState } from "react";

const NONE: string[] = [];

/** How a kind of favorites is kept. Must be stable between renders. */
export interface FavoriteRules {
  /** The list with an item added, or taken out if it was there. */
  toggled: (favorites: string[], item: string) => string[];
  /** Whether starring an item would go past the most kept. */
  full: (favorites: string[], item: string) => boolean;
  /** Error code of a star refused because the list is full. */
  fullCode: string;
  save: (favorites: string[]) => Promise<void>;
}

const keyOf = (favorites: string[]) => favorites.join("\n");

/**
 * Favorites, from the engine's `saved` list. A star shows at once (the
 * change is sent behind it); should the engine refuse it, the saved list
 * comes back and `onError` tells why. A star too many is refused here, with
 * its own code, and nothing is sent: `toggle` then answers `false`.
 */
export function useFavorites(
  saved: string[] | undefined,
  rules: FavoriteRules,
  onError: (e: unknown) => void,
) {
  const engine = saved ?? NONE;
  const [shown, setShown] = useState<string[] | null>(null);
  const key = keyOf(engine);
  // Lists sent and not seen back from the engine yet, oldest first.
  const sent = useRef<string[]>([]);

  // The engine's list changed: it now tells what to show, unless it only
  // caught up with an earlier star while a later one is on its way.
  useEffect(() => {
    const at = sent.current.indexOf(key);
    if (at >= 0 && at < sent.current.length - 1) {
      sent.current = sent.current.slice(at + 1);
      return;
    }
    sent.current = [];
    setShown(null);
  }, [key]);

  const favorites = shown ?? engine;
  const toggle = useCallback(
    (item: string): boolean => {
      if (rules.full(favorites, item)) {
        onError(rules.fullCode);
        return false;
      }
      const next = rules.toggled(favorites, item);
      const nextKey = keyOf(next);
      setShown(next);
      sent.current = [...sent.current, nextKey];
      Promise.resolve(rules.save(next)).catch((e: unknown) => {
        // A later star has its own answer.
        if (sent.current.at(-1) === nextKey) {
          sent.current = [];
          setShown(null);
        }
        onError(e);
      });
      return true;
    },
    [favorites, rules, onError],
  );
  return { favorites, toggle };
}
