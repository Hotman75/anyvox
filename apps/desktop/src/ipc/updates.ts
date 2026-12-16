import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { UpdateStatus } from "./types";

// Channel name set in apps/desktop/src-tauri/src/updates/mod.rs.
const STATUS_CHANNEL = "updates:status";

/** Where the update stands. Never waits for the network. */
export const getUpdateStatus = () => invoke<UpdateStatus>("update_status");
/**
 * Downloads and installs the update offered, then starts Anyvox again.
 * Answers at once: the status tells the rest.
 */
export const installUpdate = () => invoke<void>("install_update");
/** Puts the offer off until the next start, or a newer version. */
export const postponeUpdate = () => invoke<void>("postpone_update");

/** Called at every change of the update's status. */
export const onUpdateStatus = (handler: (status: UpdateStatus) => void): Promise<UnlistenFn> =>
  listen<UpdateStatus>(STATUS_CHANNEL, (e) => handler(e.payload));
