import { useEffect } from "react";
import { takeStartRefusal } from "../ipc/engine";
import { errorCode } from "../ipc/errors";
import { useEngine } from "./engine";

/**
 * Shows why a start asked by the shortcut or the tray icon was refused: the
 * engine told it before this window opened. Asked once `ready`, so that
 * reading the first snapshot does not come after it.
 */
export function useStartRefusal(ready: boolean) {
  const setError = useEngine((s) => s.setError);
  useEffect(() => {
    if (!ready) return;
    takeStartRefusal().then(
      (code) => {
        if (typeof code === "string") setError(errorCode(code));
      },
      () => {},
    );
  }, [ready, setError]);
}
