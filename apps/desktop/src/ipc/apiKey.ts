import { invoke } from "@tauri-apps/api/core";

/** The key goes to Rust and never comes back: only its presence does. */
export const setApiKey = (key: string) => invoke<void>("set_api_key", { key });
/**
 * Checks the key with Google, then stores it only if accepted. Rejects with
 * an error code (`api_key_rejected`, `network`…); the key is never stored then.
 */
export const verifyAndStoreApiKey = (key: string) =>
  invoke<void>("verify_and_store_api_key", { key });
export const clearApiKey = () => invoke<void>("clear_api_key");
export const hasApiKey = () => invoke<boolean>("has_api_key");
