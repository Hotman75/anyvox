import {
  pauseShortcutProblem,
  setPauseShortcut,
  setToggleShortcut,
  setTypedShortcut,
  toggleShortcutProblem,
  typedShortcutProblem,
} from "../../ipc/settings";
import type { ErrorCode } from "../../ipc/types";

/** What a global shortcut does: switch translation, pause it, or open the typed one. */
export type ShortcutRole = "toggle" | "pause" | "typed";

/** The other global shortcuts, whose keys one cannot take. */
export type OtherShortcuts = Partial<Record<ShortcutRole, string | null>>;

interface ShortcutRoleInfo {
  /** Saves the shortcut; `null`: none. */
  save: (shortcut: string | null) => Promise<void>;
  /** Why the saved shortcut does not work; `null` when it does. */
  problem: () => Promise<ErrorCode | null>;
  /** Identifier of its settings row. */
  id: string;
  /** Translation key of its name. */
  title: string;
  /** Translation key telling another shortcut that this one has its keys. */
  used: string;
}

/** Each shortcut, with its commands and its words. */
export const SHORTCUT_ROLES: Record<ShortcutRole, ShortcutRoleInfo> = {
  toggle: {
    save: setToggleShortcut,
    problem: toggleShortcutProblem,
    id: "g-shortcut",
    title: "settings.general.shortcut",
    used: "settings.general.shortcutRefused.usedByToggle",
  },
  pause: {
    save: setPauseShortcut,
    problem: pauseShortcutProblem,
    id: "g-pause-shortcut",
    title: "settings.general.pauseShortcut",
    used: "settings.general.shortcutRefused.usedByPause",
  },
  typed: {
    save: setTypedShortcut,
    problem: typedShortcutProblem,
    id: "g-typed-shortcut",
    title: "settings.general.typedShortcut",
    used: "settings.general.shortcutRefused.usedByTyped",
  },
};

/** Which of `others` already has the keys of `shortcut`, if any. */
export function takenBy(shortcut: string, others: OtherShortcuts): ShortcutRole | null {
  const roles = Object.keys(others) as ShortcutRole[];
  return (
    roles.find((role) => {
      const keys = others[role];
      return keys != null && sameShortcut(shortcut, keys);
    }) ?? null
  );
}

/** Whether two shortcuts, as the settings write them, are the same keys. */
function sameShortcut(a: string, b: string): boolean {
  return a.toLowerCase() === b.toLowerCase();
}
