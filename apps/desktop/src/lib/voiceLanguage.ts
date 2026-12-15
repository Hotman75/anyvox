// Which voices suit the language a translation is said in. The codes come
// from the service (`fr-CA`) and from the catalog (`fr`, `pt-BR`,
// `zh-Hans`): no voice nor language is named here.
import type { VoiceInfo } from "../ipc/voices";
import { currentCatalog } from "../state/languageCatalog";
import { supportedCode } from "./languages";

/** `code` with its likely script and region; `null` for a code Intl refuses. */
function fullLocale(code: string): Intl.Locale | null {
  try {
    const locale = new Intl.Locale(code);
    const known = currentCatalog().aliases[locale.language];
    return new Intl.Locale(known ?? locale.language, {
      script: locale.script,
      region: locale.region,
    }).maximize();
  } catch {
    return null;
  }
}

/**
 * Whether a voice of `voiceCode` speaks `language`: any country and any
 * script will do, unless `language` itself names one (`pt-BR`, `zh-Hans`).
 */
export function speaksLanguage(voiceCode: string, language: string): boolean {
  const wanted = supportedCode(language) ?? language;
  const voice = fullLocale(voiceCode);
  const target = fullLocale(wanted);
  if (!voice || !target) return voiceCode === wanted;
  const named = new Intl.Locale(wanted);
  return (
    voice.language === target.language &&
    (named.script === undefined || voice.script === target.script) &&
    (named.region === undefined || voice.region === target.region)
  );
}

export interface OfferedVoices {
  voices: readonly VoiceInfo[];
  /** No voice is made for the language: those of every language are offered. */
  otherLanguages: boolean;
}

/**
 * Voices to offer for a translation into `language` (`null`: not chosen yet,
 * every voice). A voice whose language the service does not tell stays, and
 * so does the `chosen` one, whatever its language.
 */
export function voicesFor(
  voices: readonly VoiceInfo[],
  language: string | null,
  chosen: string | null,
): OfferedVoices {
  if (language === null || voices.length === 0) return { voices, otherLanguages: false };
  // The list has thousands of voices, but few codes.
  const known = new Map<string, boolean>();
  const suits = ({ languageCode: code }: VoiceInfo) => {
    if (code === null) return true;
    const answer = known.get(code) ?? speaksLanguage(code, language);
    known.set(code, answer);
    return answer;
  };
  if (!voices.some(suits)) return { voices, otherLanguages: true };
  return { voices: voices.filter((v) => v.name === chosen || suits(v)), otherLanguages: false };
}
