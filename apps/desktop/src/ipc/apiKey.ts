import { invoke } from "@tauri-apps/api/core";

/** The key goes to Rust and never comes back: only its presence does. */
export const setApiKey = (key: string) => invoke<void>("set_api_key", { key });
export const clearApiKey = () => invoke<void>("clear_api_key");
export const hasApiKey = () => invoke<boolean>("has_api_key");
