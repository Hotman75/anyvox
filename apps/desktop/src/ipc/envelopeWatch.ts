import { onEnvelope } from "./events";
import { LevelsWindower } from "./levelsToEnvelope";
import { watchLevels } from "./levelsWatch";
import type { Direction, EnvelopeBatch } from "./types";

/**
 * `restart`: the windows of `direction` now come from another source (the
 * first real batch after the stand-in), so their numbers start afresh.
 */
export type EnvelopeHandler = (
  direction: Direction,
  batch: EnvelopeBatch,
  restart: boolean,
) => void;

/** Time source of the stand-in windows, ms; the browser's by default. */
export type EnvelopeClock = () => number;

/**
 * Calls `handler` with every envelope batch until the returned stop. Until a
 * direction receives its first real batch (envelope channel), its windows
 * are made from the level frames, so the traces work meanwhile (an idle
 * direction gets no real batch); the level subscription, shared with the
 * other waves of the window, also turns the real batches on.
 */
export function watchEnvelopes(
  handler: EnvelopeHandler,
  clock: EnvelopeClock = () => performance.now(),
): () => void {
  let stopped = false;
  let unlisten: (() => void) | null = null;
  const real = new Set<Direction>();
  const windower = new LevelsWindower();

  onEnvelope(({ direction, batch }) => {
    if (stopped) return;
    const restart = !real.has(direction);
    real.add(direction);
    handler(direction, batch, restart);
  }).then(
    (stop) => {
      if (stopped) stop();
      else unlisten = stop;
    },
    () => {
      // No envelope channel: the level frames stand in.
    },
  );

  const stopLevels = watchLevels((levels) => {
    if (stopped) return;
    const batches = windower.frame(levels, clock());
    for (const direction of ["outbound", "inbound"] as const) {
      if (!real.has(direction)) handler(direction, batches[direction], false);
    }
  });

  return () => {
    if (stopped) return;
    stopped = true;
    unlisten?.();
    stopLevels();
  };
}
