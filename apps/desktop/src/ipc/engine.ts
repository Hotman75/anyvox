import { invoke } from "@tauri-apps/api/core";
import type { CallScope, Mode, Snapshot } from "./types";

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const setTranslationEnabled = (enabled: boolean) =>
  invoke<void>("set_translation_enabled", { enabled });
export const toggleTranslation = () => invoke<void>("toggle_translation");
/** Voices a call translates; during a call only the chain concerned starts or stops. */
export const setCallScope = (scope: CallScope) => invoke<void>("set_call_scope", { scope });
export const setMode = (mode: Mode) => invoke<void>("set_mode", { mode });
