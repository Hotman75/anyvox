import { invoke } from "@tauri-apps/api/core";

/** Image address of the icon of application `id`; `null` when it has none. */
export const getAppIcon = (id: string) => invoke<string | null>("app_icon", { id });
