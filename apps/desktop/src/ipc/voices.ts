import { Channel, invoke } from "@tauri-apps/api/core";
import { nextRequest } from "./requests";
import type { Direction } from "./types";

/** A prebuilt voice; what the service does not say is `null`. */
export interface VoiceInfo {
  /** Name to choose the voice by. */
  name: string;
  /** Name to show instead. */
  displayName: string | null;
  languageCode: string | null;
  accent: string | null;
  gender: string | null;
  pitch: string | null;
  description: string | null;
}

/** Every prebuilt voice the key in use gives access to. */
export const voiceList = () => invoke<VoiceInfo[]>("voice_list");
/**
 * Plays `voice` to the headphones, in the language `direction` translates
 * into: the other person's for `outbound` (by default), the user's for
 * `inbound`. Ends the preview under way. `onStart` is called as the sound
 * starts. Resolves once over or stopped.
 */
export const playVoicePreview = (
  voice: string,
  onStart: () => void,
  direction: Direction = "outbound",
) =>
  invoke<void>("play_voice_preview", {
    request: nextRequest(),
    voice,
    onStart: new Channel<null>(onStart),
    direction,
  });
/** Ends the preview under way, unless another one is asked for after. */
export const stopVoicePreview = () =>
  invoke<void>("stop_voice_preview", { request: nextRequest() });
