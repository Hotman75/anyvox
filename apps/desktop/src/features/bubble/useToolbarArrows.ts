import { type KeyboardEvent, type RefObject, useCallback } from "react";
import { moveTarget } from "../../lib/arrowKeys";

/**
 * Arrows, Home and End move the focus between the usable buttons of a
 * toolbar, as its role promises; Tab still goes through them too.
 */
export function useToolbarArrows(toolbar: RefObject<HTMLElement | null>) {
  return useCallback(
    (e: KeyboardEvent) => {
      const buttons = [
        ...(toolbar.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? []),
      ];
      const at = buttons.findIndex((b) => b === document.activeElement);
      const next = moveTarget(e.key, at, buttons.length);
      if (next === null) return;
      e.preventDefault();
      buttons[next]?.focus();
    },
    [toolbar],
  );
}
