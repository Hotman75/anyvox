import { useEffect } from "react";
import { useEngine } from "../../state/engine";

/** How often the duration of a running recording is read again. */
const EVERY_MS = 1000;

/**
 * The engine sends no event while a "speak" recording grows: its snapshot
 * is read again every second while `recording` is set.
 */
export function useRecordingRefresh(recording: boolean) {
  const reload = useEngine((s) => s.reload);
  useEffect(() => {
    if (!recording) return;
    const timer = setInterval(reload, EVERY_MS);
    return () => clearInterval(timer);
  }, [recording, reload]);
}
