import { invoke } from "@tauri-apps/api/core";
import type { KeySlot } from "./types";

/** The key goes to Rust and never comes back: only its presence does. */
export const setApiKey = (slot: KeySlot, key: string) =>
  invoke<void>("set_api_key", { slot, key });
/**
 * Checks the key with Google, then stores it in `slot` only if accepted.
 * Rejects with an error code (`api_key_rejected`, `network`…); the key is
 * never stored then.
 */
export const verifyAndStoreApiKey = (slot: KeySlot, key: string) =>
  invoke<void>("verify_and_store_api_key", { slot, key });
export const clearApiKey = (slot: KeySlot) => invoke<void>("clear_api_key", { slot });
/**
 * Chooses the key used at the next connection. Rejects with
 * `api_key_missing` when that slot holds no key.
 */
export const selectApiKey = (slot: KeySlot) => invoke<void>("select_api_key", { slot });
export const hasApiKey = () => invoke<boolean>("has_api_key");
/**
 * Opens Google's API key page in the default browser. The address is fixed
 * in Rust: the interface cannot pass one.
 */
export const openApiKeyPage = () => invoke<void>("open_api_key_page");
