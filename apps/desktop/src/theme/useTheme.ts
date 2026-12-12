import { useEffect } from "react";
import type { Theme } from "../ipc/types";
import { isLight } from "./resolveTheme";

const LIGHT_QUERY = "(prefers-color-scheme: light)";

/** Applies `theme` to the document, following Windows when it is `system`. */
export function useTheme(theme: Theme): void {
  useEffect(() => {
    const query = window.matchMedia(LIGHT_QUERY);
    const apply = () =>
      document.documentElement.classList.toggle("light", isLight(theme, query.matches));
    apply();
    query.addEventListener("change", apply);
    return () => query.removeEventListener("change", apply);
  }, [theme]);
}
