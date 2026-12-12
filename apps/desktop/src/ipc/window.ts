import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Level frames are sent to this window only while subscribed. */
export const setLevelsSubscribed = (subscribed: boolean) =>
  invoke<void>("set_levels_subscribed", { subscribed });

/** Sections of the settings window (checked again in Rust). */
export type SettingsSection = "general" | "tryVoice" | "audio" | "voice" | "key" | "usage";

/** Opens the settings window on `section`, or brings it forward. */
export const openSettingsWindow = (section: SettingsSection = "general") =>
  invoke<void>("open_settings_window", { section });

// Event name set in apps/desktop/src-tauri/src/settings_window.rs.
const SECTION_EVENT = "settings:section";

/** An open settings window is asked to show another section. */
export const onSettingsSection = (handler: (section: string) => void): Promise<UnlistenFn> =>
  listen<string>(SECTION_EVENT, (e) => handler(e.payload));

/**
 * Last section requested from Rust: read once listening, as a request sent
 * while this window loaded reached nobody.
 */
export const requestedSettingsSection = () => invoke<string>("settings_section");

/** Title bar actions (the windows draw their own). */
export const minimizeWindow = () => getCurrentWindow().minimize();
export const closeWindow = () => getCurrentWindow().close();
