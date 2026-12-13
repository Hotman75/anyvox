import { invoke } from "@tauri-apps/api/core";
import type { SpeakOutput, SpeakPlayback } from "./types";

/** A playback device (`deviceId: null` follows Windows) or a file; refused while translating. */
export const setSpeakOutput = (output: SpeakOutput) => invoke<void>("set_speak_output", { output });
/** Continuous or sentence by sentence; refused while translating. */
export const setSpeakPlayback = (playback: SpeakPlayback) =>
  invoke<void>("set_speak_playback", { playback });
/** `true` closes the microphone while the translation plays on a device ("I listen with headphones" off). */
export const setSpeakEchoGuard = (enabled: boolean) =>
  invoke<void>("set_speak_echo_guard", { enabled });
