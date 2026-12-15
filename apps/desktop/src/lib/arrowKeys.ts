/** Keys that move within a group, and where to. */
const MOVES: Record<string, "prev" | "next" | "first" | "last"> = {
  ArrowLeft: "prev",
  ArrowUp: "prev",
  ArrowRight: "next",
  ArrowDown: "next",
  Home: "first",
  End: "last",
};

/**
 * Index `key` moves to among `count` items, going round at both ends;
 * `null` when the key does not move. `at` is the current index, negative
 * when none is.
 */
export function moveTarget(key: string, at: number, count: number): number | null {
  const move = MOVES[key];
  if (!move || count === 0) return null;
  if (move === "first") return 0;
  if (move === "last") return count - 1;
  if (move === "next") return at < 0 ? 0 : (at + 1) % count;
  return at < 0 ? count - 1 : (at - 1 + count) % count;
}
