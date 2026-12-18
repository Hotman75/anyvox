import { create } from "zustand";
import { leaveTryVoice } from "../ipc/engine";
import type { SettingsPage } from "../ipc/window";

interface SettingsPageStore {
  /** What the settings show over the main window; `null` while closed. */
  page: SettingsPage | null;
  open: (page: SettingsPage) => void;
  close: () => void;
}

/**
 * The settings, a page of the main window. Leaving "try my voice" ends the
 * one this window started (even if the switch to it was asked and not
 * confirmed yet); Rust knows which window started it, so merely visiting
 * the section never changes the mode nor stops a translation going on.
 */
export const useSettingsPage = create<SettingsPageStore>((set, get) => {
  const go = (page: SettingsPage | null) => {
    if (get().page === "tryVoice" && page !== "tryVoice") {
      void Promise.resolve(leaveTryVoice()).catch(() => {});
    }
    set({ page });
  };
  return { page: null, open: go, close: () => go(null) };
});
