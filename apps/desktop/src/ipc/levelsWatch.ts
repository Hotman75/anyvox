import { onLevels } from "./events";
import type { Levels } from "./types";
import { setLevelsSubscribed } from "./window";

// Level frames are sent to a window only while it is subscribed. Several
// waves of the same window share that subscription: the first one asks for
// the frames, the last one to leave stops them.
let watchers = 0;

/** Calls `handler` with every level frame until the returned stop. */
export function watchLevels(handler: (levels: Levels) => void): () => void {
  let stopped = false;
  let unlisten: (() => void) | null = null;
  onLevels(handler).then(
    (stop) => {
      if (stopped) stop();
      else unlisten = stop;
    },
    () => {
      // No level channel: the waves stay at rest.
    },
  );
  watchers += 1;
  if (watchers === 1) void setLevelsSubscribed(true).catch(() => {});
  return () => {
    if (stopped) return;
    stopped = true;
    unlisten?.();
    watchers -= 1;
    if (watchers === 0) void setLevelsSubscribed(false).catch(() => {});
  };
}
