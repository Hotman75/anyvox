import type { VoiceInfo } from "../ipc/voices";

/** A voice the service says nothing about, but for `known`. */
export const voice = (name: string, known: Partial<VoiceInfo> = {}): VoiceInfo => ({
  name,
  displayName: null,
  languageCode: null,
  accent: null,
  gender: null,
  pitch: null,
  description: null,
  ...known,
});

/** A short list: two women and a man, described in different ways. */
export const VOICES: VoiceInfo[] = [
  voice("test-zoe", { displayName: "Zoé", gender: "FEMALE", description: "Calm and warm" }),
  voice("test-bob", { displayName: "Bob", gender: "male", accent: "Scottish", pitch: "low" }),
  voice("test-ana", { gender: "female", languageCode: "es" }),
];
