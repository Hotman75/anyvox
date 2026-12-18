import { useEffect } from "react";
import { useEngine } from "../../state/engine";
import { isPassing } from "./bubbleNotice";

/** How long the bubble tells an error that nothing else ends, ms. */
const SHOWN_MS = 30_000;

/** Clears from the bubble an error told for long enough. */
export function usePassingError(): void {
  const lastError = useEngine((s) => s.lastError);
  const setError = useEngine((s) => s.setError);
  useEffect(() => {
    if (!isPassing(lastError)) return;
    const timer = setTimeout(() => setError(null), SHOWN_MS);
    return () => clearTimeout(timer);
  }, [lastError, setError]);
}
