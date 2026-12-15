import { useEffect, useRef, useState } from "react";
import { setMode } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import type { Snapshot } from "../../ipc/types";
import { currentError } from "../../lib/currentError";
import { useEngine } from "../../state/engine";
import type { Mode } from "./ModeTabs";

export interface ModeTabsState {
  /** The tab on screen. */
  shown: Mode;
  /** The mode translating now, when another tab is only looked at. */
  busyIn: Mode | null;
  /** The engine is switching to the tab on screen: nothing to start yet. */
  syncing: boolean;
  pick: (mode: Mode) => void;
}

/**
 * Which tab the main window shows. While translating, another tab is only
 * looked at: the engine keeps its mode and its translation. Once translation
 * stops, the engine follows the tab on screen, unless the stop left
 * something to see in the running mode (an error, a recording to save): the
 * window then goes back to it. A mode changed elsewhere (the bubble) wins
 * over the tab looked at.
 */
export function useModeTabs(snapshot: Snapshot): ModeTabsState {
  const setError = useEngine((s) => s.setError);
  const lastError = useEngine(currentError);
  const [viewed, setViewed] = useState<Mode | null>(null);
  const engineMode = snapshot.mode;
  const translating = snapshot.translationEnabled;
  const previous = useRef(engineMode);
  const recordingReady = snapshot.mode === "speak" && snapshot.recording.state === "ready";
  const stayOnRunning = lastError !== null || recordingReady;

  useEffect(() => {
    const changedElsewhere = previous.current !== engineMode;
    previous.current = engineMode;
    if (viewed === null) return;
    if (changedElsewhere || engineMode === viewed || (!translating && stayOnRunning)) {
      setViewed(null);
      return;
    }
    if (!translating) {
      setMode(viewed).catch((e: unknown) => {
        setViewed(null);
        setError(errorCode(e));
      });
    }
  }, [engineMode, translating, viewed, stayOnRunning, setError]);

  const running: Mode = engineMode === "tryVoice" ? "call" : engineMode;
  const pick = (mode: Mode) => {
    // "Try my voice" belongs to the settings: a tab ends it, as before.
    if (translating && engineMode !== "tryVoice") {
      setViewed(mode === engineMode ? null : mode);
      return;
    }
    setViewed(null);
    if (mode !== engineMode) setMode(mode).catch((e: unknown) => setError(errorCode(e)));
  };

  const shown = viewed ?? running;
  const elsewhere = viewed !== null && viewed !== engineMode;
  const busyIn = translating && elsewhere ? running : null;
  return { shown, busyIn, syncing: !translating && elsewhere, pick };
}
