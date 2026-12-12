import { invoke } from "@tauri-apps/api/core";

/** Level frames are sent to this window only while subscribed. */
export const setLevelsSubscribed = (subscribed: boolean) =>
  invoke<void>("set_levels_subscribed", { subscribed });
