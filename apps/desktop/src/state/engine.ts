import { create } from "zustand";
import { getSnapshot } from "../ipc/engine";
import { onEngineEvent } from "../ipc/events";
import type { EngineEvent, ErrorCode, Snapshot } from "../ipc/types";

interface EngineStore {
  snapshot: Snapshot | null;
  eventsReceived: number;
  lastError: ErrorCode | null;
  setError: (code: ErrorCode | null) => void;
  /** Listens to the engine, then reads its snapshot. Returns the cleanup. */
  connect: () => () => void;
}

export const useEngine = create<EngineStore>((set) => {
  const refresh = () => void getSnapshot().then((snapshot) => set({ snapshot }));

  const apply = (event: EngineEvent) => {
    set((s) => ({ eventsReceived: s.eventsReceived + 1 }));
    if (event.type === "error") set({ lastError: event.data.code });
    // The engine publishes its snapshot before its events: re-reading it is
    // always consistent. J1-18 may apply events in place instead.
    if (event.type !== "translationElapsed") refresh();
  };

  return {
    snapshot: null,
    eventsReceived: 0,
    lastError: null,
    setError: (code) => set({ lastError: code }),
    connect: () => {
      let stopped = false;
      let unlisten: (() => void) | null = null;
      // Listen first, so nothing published after the snapshot is missed.
      void onEngineEvent(apply).then((stop) => {
        if (stopped) stop();
        else unlisten = stop;
        refresh();
      });
      return () => {
        stopped = true;
        unlisten?.();
      };
    },
  };
});
