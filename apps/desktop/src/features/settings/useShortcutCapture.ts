import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../../ipc/errors";
import { suspendToggleShortcut } from "../../ipc/settings";
import type { ErrorCode } from "../../ipc/types";
import { type KeyRefusal, readKeyPress } from "../../lib/shortcutKeys";
import { SHORTCUT_ROLES, type ShortcutRole, sameShortcut } from "./shortcutRoles";

/** Why pressed keys will not do: a key reading, or the other shortcut's keys. */
export type CaptureRefusal = KeyRefusal | "usedByOther";

/**
 * Capture of a global shortcut (`role`). The shortcuts are released while
 * the user presses keys, since Windows would keep them from the window, and
 * taken back as soon as the capture ends, whatever the way. Also taken back
 * first thing: a page that crashed or reloaded during a capture left them
 * released. `other`: the other shortcut, whose keys are refused here.
 */
export function useShortcutCapture(role: ShortcutRole = "toggle", other: string | null = null) {
  const { save, problem: readSavedProblem } = SHORTCUT_ROLES[role];
  const [capturing, setCapturing] = useState(false);
  const [refusal, setRefusal] = useState<CaptureRefusal | null>(null);
  /** Why the last change was refused. */
  const [error, setError] = useState<ErrorCode | null>(null);
  /** Why the saved shortcut does not work. */
  const [problem, setProblem] = useState<ErrorCode | null>(null);
  // Same as `capturing`, readable between two renders.
  const active = useRef(false);
  // One command at a time, in order: releasing after taking back would
  // leave the application without its shortcut.
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const enqueue = useCallback((action: () => Promise<unknown>) => {
    queue.current = queue.current.then(action).catch((e: unknown) => setError(errorCode(e)));
  }, []);
  const readProblem = useCallback(
    () =>
      enqueue(async () => {
        const code = await readSavedProblem();
        setProblem(typeof code === "string" ? errorCode(code) : null);
      }),
    [enqueue, readSavedProblem],
  );

  const stop = useCallback(() => {
    if (!active.current) return;
    active.current = false;
    setCapturing(false);
    setRefusal(null);
    enqueue(() => suspendToggleShortcut(false));
    readProblem();
  }, [enqueue, readProblem]);

  useEffect(() => {
    enqueue(() => suspendToggleShortcut(false));
    readProblem();
    return stop;
  }, [enqueue, readProblem, stop]);

  const start = () => {
    if (active.current) return;
    active.current = true;
    setCapturing(true);
    setRefusal(null);
    setError(null);
    enqueue(() => suspendToggleShortcut(true));
  };

  const change = (shortcut: string | null) => {
    setError(null);
    enqueue(() => save(shortcut));
    // Ends the capture if there is one, and reads the state again.
    if (active.current) stop();
    else readProblem();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!active.current) return;
    // Tab goes on to the next control, which ends the capture.
    if (e.key === "Tab") return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (e.key === "Escape") {
      stop();
      return;
    }
    const reading = readKeyPress(e.nativeEvent);
    if (reading.kind === "shortcut" && other !== null && sameShortcut(reading.text, other)) {
      setRefusal("usedByOther");
    } else if (reading.kind === "shortcut") change(reading.text);
    else setRefusal(reading.kind === "refused" ? reading.reason : null);
  };

  return {
    capturing,
    refusal,
    error,
    problem,
    start,
    cancel: stop,
    clear: () => change(null),
    dismissError: () => setError(null),
    onKeyDown,
  };
}
