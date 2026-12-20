import { invoke } from "@tauri-apps/api/core";
import type { CallScope, ErrorCode, Mode, Snapshot } from "./types";

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const setTranslationEnabled = (enabled: boolean) =>
  invoke<void>("set_translation_enabled", { enabled });
export const toggleTranslation = () => invoke<void>("toggle_translation");
/** Why a start asked by the shortcut or the tray icon was refused; given once. */
export const takeStartRefusal = () => invoke<ErrorCode | null>("take_start_refusal");
/** Voices a call translates; during a call only the chain concerned starts or stops. */
export const setCallScope = (scope: CallScope) => invoke<void>("set_call_scope", { scope });
export const setMode = (mode: Mode) => invoke<void>("set_mode", { mode });
/** Ends the recording of "try my voice": its translation plays, then the call mode is back. */
export const finishTryVoice = () => invoke<void>("finish_try_voice");
/**
 * The calling window stops showing "try my voice": Rust goes back to the
 * call mode only if this window's "try my voice" is the one running.
 */
export const leaveTryVoice = () => invoke<void>("leave_try_voice");
