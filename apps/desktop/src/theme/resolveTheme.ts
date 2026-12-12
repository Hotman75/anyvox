import type { Theme } from "../ipc/types";

/** Whether the windows are light, given the setting and Windows' choice. */
export function isLight(theme: Theme, systemPrefersLight: boolean): boolean {
  return theme === "system" ? systemPrefersLight : theme === "light";
}
