import { useEffect, useRef } from "react";

/** What closed an open list: a press elsewhere, Escape, or the window left. */
export type DismissReason = "outside" | "escape" | "windowBlur";

interface DismissOptions {
  /** Also closes when the window loses the focus (a click in another app). */
  windowBlur?: boolean;
}

/**
 * Closes an open drop-down list on a press anywhere outside it, and on
 * Escape when the list itself did not handle it.
 *
 * The press is caught as `pointerdown` in the capture phase: Tauri's drag
 * regions (title bar, bubble) stop the `mousedown` before the page sees
 * it, and a press there moves no focus, so neither a `mousedown` listener
 * nor a blur would close the list. An Escape already handled by the list
 * (`preventDefault`) is left to it, so it closes once.
 */
export function useDismiss(
  open: boolean,
  isInside: (target: Node) => boolean,
  onDismiss: (reason: DismissReason) => void,
  { windowBlur = false }: DismissOptions = {},
): void {
  // The latest callbacks, without listening again at each render.
  const inside = useRef(isInside);
  const dismiss = useRef(onDismiss);
  inside.current = isInside;
  dismiss.current = onDismiss;

  useEffect(() => {
    if (!open) return;
    const press = (e: PointerEvent) => {
      const target = e.target;
      if (target instanceof Node && inside.current(target)) return;
      dismiss.current("outside");
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      // Used here: the page behind does not go back too.
      e.preventDefault();
      dismiss.current("escape");
    };
    const leave = () => dismiss.current("windowBlur");
    document.addEventListener("pointerdown", press, true);
    document.addEventListener("keydown", key);
    if (windowBlur) window.addEventListener("blur", leave);
    return () => {
      document.removeEventListener("pointerdown", press, true);
      document.removeEventListener("keydown", key);
      if (windowBlur) window.removeEventListener("blur", leave);
    };
  }, [open, windowBlur]);
}
