import { invoke } from "@tauri-apps/api/core";

/** Application translated in "listen" mode; `null` listens to none. */
export const selectListenApp = (id: string | null) => invoke<void>("select_listen_app", { id });
/**
 * Volume of the original (listened application, other side of a call) while
 * the translation plays, in percent (5 to 100).
 */
export const setOriginalVolume = (percent: number) =>
  invoke<void>("set_original_volume", { percent });
