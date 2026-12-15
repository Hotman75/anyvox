// Search and wording of the prebuilt voices. What describes a voice comes
// from the service, in its own words; no voice is named here.
import type { VoiceInfo } from "../ipc/voices";
import { fold, languageName } from "./languages";

/** Most voices shown at once: the service has about two thousand. */
export const MAX_SHOWN = 50;

/** Filter that keeps every gender. */
export const ANY_GENDER = "";

/** Genders the interface has a word for; another one shows as received. */
const NAMED_GENDERS = ["female", "male", "neutral"] as const;
export type NamedGender = (typeof NAMED_GENDERS)[number];

export const namedGender = (gender: string): NamedGender | null =>
  NAMED_GENDERS.find((g) => g === gender) ?? null;

/** A voice ready to be searched. */
export interface VoiceEntry {
  voice: VoiceInfo;
  label: string;
  /** Lower case; empty when the service does not say. */
  gender: string;
  /** Folded text the search looks into. */
  text: string;
}

/** Name to show for a voice. */
const voiceLabel = (voice: VoiceInfo) => voice.displayName ?? voice.name;

/** Name to show for a chosen `name`, in the list or not. */
export function chosenLabel(voices: readonly VoiceInfo[] | null, name: string): string {
  const voice = voices?.find((v) => v.name === name);
  return voice ? voiceLabel(voice) : name;
}

/** Whether a loaded list lacks `name`: that voice is no longer offered. */
export const isNotListed = (voices: readonly VoiceInfo[] | null, name: string): boolean =>
  voices !== null && !voices.some((v) => v.name === name);

/** Entries of `voices`, sorted by name; languages named in `uiLanguage`. */
export function voiceEntries(voices: readonly VoiceInfo[], uiLanguage: string): VoiceEntry[] {
  const collator = new Intl.Collator(uiLanguage);
  const searched = (v: VoiceInfo) => [
    v.name,
    v.displayName,
    v.languageCode,
    v.languageCode && languageName(v.languageCode, uiLanguage),
    v.accent,
    v.pitch,
    v.description,
  ];
  return voices
    .map((voice) => ({
      voice,
      label: voiceLabel(voice),
      gender: voice.gender?.trim().toLowerCase() ?? "",
      text: fold(searched(voice).filter(Boolean).join(" ")),
    }))
    .sort((a, b) => collator.compare(a.label, b.label));
}

/** Genders found in the list, the named ones first. */
export function gendersOf(entries: readonly VoiceEntry[]): string[] {
  const found = new Set(entries.map((e) => e.gender).filter(Boolean));
  const named = NAMED_GENDERS.filter((g) => found.has(g));
  const others = [...found].filter((g) => !namedGender(g)).sort();
  return [...named, ...others];
}

/** Entries of `gender` whose text has every word of `query`. */
export function searchVoices(
  entries: readonly VoiceEntry[],
  query: string,
  gender: string,
): VoiceEntry[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  return entries.filter(
    (e) => (gender === ANY_GENDER || e.gender === gender) && words.every((w) => e.text.includes(w)),
  );
}

/** `entries` with the `chosen` voice first, when it is one of them. */
export function chosenFirst(entries: readonly VoiceEntry[], chosen: string | null): VoiceEntry[] {
  const isChosen = (e: VoiceEntry) => e.voice.name === chosen;
  return [...entries.filter(isChosen), ...entries.filter((e) => !isChosen(e))];
}

/**
 * Line under a voice's name: its gender (`genderText`), its language, then
 * its description, or its accent and pitch without one.
 */
export function voiceDetails(
  { voice }: VoiceEntry,
  genderText: string | null,
  uiLanguage: string,
): string {
  const words = voice.description ? [voice.description] : [voice.accent, voice.pitch];
  const language = voice.languageCode && languageName(voice.languageCode, uiLanguage);
  return [genderText, language, ...words].filter(Boolean).join(" · ");
}
