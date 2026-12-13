import { invoke } from "@tauri-apps/api/core";

/** Application translated in "listen" mode; `null` listens to none. */
export const selectListenApp = (id: string | null) => invoke<void>("select_listen_app", { id });
/** Volume of the original while the translation plays, in percent (5 to 100). */
export const setListenVolume = (percent: number) => invoke<void>("set_listen_volume", { percent });
