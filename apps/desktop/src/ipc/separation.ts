import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SeparationSetup } from "./types";

// Channel name set in apps/desktop/src-tauri/src/separation_setup/mod.rs.
const SETUP_CHANNEL = "separation:setup";

/** Where the download of the files that tell people apart stands. Never waits for the network. */
export const separationSetupStatus = () =>
  invoke<SeparationSetup>("separation_setup_status");
/**
 * Downloads the files, then turns "One voice per person" on. Answers at
 * once: the status tells the rest.
 */
export const installSeparation = () => invoke<void>("install_separation");
/** Gives up the download under way. */
export const cancelSeparationInstall = () => invoke<void>("cancel_separation_install");
/** Opens Microsoft's page of the Visual C++ libraries in the browser. */
export const openVisualCppPage = () => invoke<void>("open_visual_cpp_page");

/** Called at every change of the download. */
export const onSeparationSetup = (handler: (setup: SeparationSetup) => void): Promise<UnlistenFn> =>
  listen<SeparationSetup>(SETUP_CHANNEL, (e) => handler(e.payload));
