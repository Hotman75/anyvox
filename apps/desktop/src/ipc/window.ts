import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Level frames are sent to this window only while subscribed. */
export const setLevelsSubscribed = (subscribed: boolean) =>
  invoke<void>("set_levels_subscribed", { subscribed });

/** Sections of the settings (checked again in Rust). */
export type SettingsSection = "general" | "tryVoice" | "audio" | "voice" | "key" | "usage";

/** What the settings show: the list of their sections, or one of them. */
export type SettingsPage = "menu" | SettingsSection;

// Event name set in apps/desktop/src-tauri/src/settings_page.rs.
const SECTION_EVENT = "settings:section";

/** The tray or the bubble asked for the settings: the page waits in Rust. */
export const onSettingsAsked = (handler: () => void): Promise<UnlistenFn> =>
  listen<null>(SECTION_EVENT, () => handler());

/**
 * Page asked for from elsewhere, once; `null` when none waits. Taken once
 * listening too: a request sent while this window loaded reached nobody.
 */
export const takeSettingsSection = () => invoke<string | null>("take_settings_section");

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

/**
 * Makes the main window high enough for what it shows, in CSS pixels; Rust
 * keeps it at least as high as the user made it, and on its screen, and waits
 * while it is minimised, maximised or arranged by Windows.
 */
export const fitMain = (height: number) =>
  invoke<void>("fit_main", { height: Math.ceil(height) });

/**
 * Makes room for `beside` CSS pixels at the right of the main window, on top
 * of its own width; 0 takes that room back.
 */
export const widenMain = (beside: number) => invoke<void>("widen_main", { beside });

/** Opens the floating typed translation, or closes it. */
export const toggleTypedWindow = () => invoke<void>("toggle_typed_window");

/** Closes the floating typed translation, from its own page. */
export const closeTypedWindow = () => invoke<void>("close_typed_window");

/** Whether the floating typed translation is open. */
export const typedWindowOpen = () => invoke<boolean>("typed_window_open");

// Event name set in apps/desktop/src-tauri/src/typed_window.rs; sent to the
// bubble and to the main window.
const TYPED_OPEN_EVENT = "typed:open";

/** The floating typed translation opened or closed. */
export const onTypedWindowOpen = (handler: (open: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>(TYPED_OPEN_EVENT, (e) => handler(e.payload));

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
