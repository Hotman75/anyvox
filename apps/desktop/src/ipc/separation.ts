import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SeparationSetup, VoiceOption } from "./types";

// Channel name set in apps/desktop/src-tauri/src/separation_setup/mod.rs.
const SETUP_CHANNEL = "separation:setup";

/** Where the download of the files of `option` stands. Never waits for the network. */
export const separationSetupStatus = (option: VoiceOption) =>
  invoke<SeparationSetup>("separation_setup_status", { option });
/**
 * Downloads the files of `option`, then turns it on. Answers at once: the status
 * tells the rest.
 */
export const installSeparation = (option: VoiceOption) =>
  invoke<void>("install_separation", { option });
/** Gives up the download under way. */
export const cancelSeparationInstall = (option: VoiceOption) =>
  invoke<void>("cancel_separation_install", { option });
/** Opens Microsoft's page of the Visual C++ libraries in the browser. */
export const openVisualCppPage = () => invoke<void>("open_visual_cpp_page");

/** Called at every change of either option's download. */
export const onSeparationSetup = (handler: (setup: SeparationSetup) => void): Promise<UnlistenFn> =>
  listen<SeparationSetup>(SETUP_CHANNEL, (e) => handler(e.payload));
