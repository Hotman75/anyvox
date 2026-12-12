import { invoke } from "@tauri-apps/api/core";
import type { Direction, Snapshot } from "./types";

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const setTranslationEnabled = (enabled: boolean) =>
  invoke<void>("set_translation_enabled", { enabled });
export const toggleTranslation = () => invoke<void>("toggle_translation");
export const setDirectionEnabled = (direction: Direction, enabled: boolean) =>
  invoke<void>("set_direction_enabled", { direction, enabled });
