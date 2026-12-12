import { invoke } from "@tauri-apps/api/core";

/** `null` follows the system default. */
export const selectMicrophone = (id: string | null) => invoke<void>("select_microphone", { id });
/** `null` follows the system default. */
export const selectHeadphones = (id: string | null) => invoke<void>("select_headphones", { id });
export const selectCallApp = (id: string | null) => invoke<void>("select_call_app", { id });
