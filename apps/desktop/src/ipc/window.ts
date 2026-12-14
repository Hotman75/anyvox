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
/**
 * Closes the calling window. For the main window, Rust applies the user's
 * choice (keep running in the tray, or quit with its confirmation).
 */
export const closeWindow = () => getCurrentWindow().close();

/** Floating mode: the bubble replaces the main window (the engine goes on). */
export const showBubbleWindow = () => invoke<void>("show_bubble_window");

/** Back from the bubble to the main window. */
export const showMainWindow = () => invoke<void>("show_main_window");

/** Room around the bubble on its screen, in CSS pixels. */
export interface BubbleRoom {
  above: number;
  below: number;
}

/**
 * Room above and below the bubble in its screen's work area; `null` when
 * the screen is unknown.
 */
export const bubbleRoom = () => invoke<BubbleRoom | null>("bubble_room");

/**
 * Fits the bubble window to its content, in CSS pixels, raised `lift` above
 * the bubble (its language panel shows above it); Rust keeps the bubble
 * itself in place, and its remembered position the bubble's own.
 */
export const fitBubble = (width: number, height: number, lift: number) =>
  invoke<void>("fit_bubble", { width: Math.ceil(width), height: Math.ceil(height), lift });
