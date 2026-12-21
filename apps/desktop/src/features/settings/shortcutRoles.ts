import {
  pauseShortcutProblem,
  setPauseShortcut,
  setToggleShortcut,
  toggleShortcutProblem,
} from "../../ipc/settings";
import type { ErrorCode } from "../../ipc/types";

/** What a global shortcut does: switch translation, or pause it. */
export type ShortcutRole = "toggle" | "pause";

interface ShortcutRoleInfo {
  /** Saves the shortcut; `null`: none. */
  save: (shortcut: string | null) => Promise<void>;
  /** Why the saved shortcut does not work; `null` when it does. */
  problem: () => Promise<ErrorCode | null>;
  /** Identifier of its settings row. */
  id: string;
  /** Translation key of its name. */
  title: string;
  /** Translation key telling that the other shortcut has these keys. */
  usedByOther: string;
}

/** Each shortcut, with its commands and its words. */
export const SHORTCUT_ROLES: Record<ShortcutRole, ShortcutRoleInfo> = {
  toggle: {
    save: setToggleShortcut,
    problem: toggleShortcutProblem,
    id: "g-shortcut",
    title: "settings.general.shortcut",
    usedByOther: "settings.general.shortcutRefused.usedByPause",
  },
  pause: {
    save: setPauseShortcut,
    problem: pauseShortcutProblem,
    id: "g-pause-shortcut",
    title: "settings.general.pauseShortcut",
    usedByOther: "settings.general.shortcutRefused.usedByToggle",
  },
};

/** Whether two shortcuts, as the settings write them, are the same keys. */
export function sameShortcut(a: string, b: string): boolean {
  return a.toLowerCase() === b.toLowerCase();
}
