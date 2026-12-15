import { useEffect } from "react";
import { suspendToggleShortcut } from "../../ipc/settings";

/**
 * Takes the global shortcut back when the page loads, whatever its section:
 * a page that crashed or reloaded during a capture left it released. Does
 * nothing when the shortcut is already there.
 */
export function useResumeShortcut() {
  useEffect(() => {
    // A refusal is told by the shortcut's own row.
    void Promise.resolve(suspendToggleShortcut(false)).catch(() => {});
  }, []);
}
