import en from "./en.json";
import fr from "./fr.json";
import type { Lang } from "./routes";

export type Texts = typeof en;

// A key missing from one language fails `npm run check`.
const ALL: Record<Lang, Texts> = { en, fr };

export function texts(lang: Lang): Texts {
  return ALL[lang];
}
