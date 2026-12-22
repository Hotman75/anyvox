export const LANGS = ["en", "fr"] as const;
export type Lang = (typeof LANGS)[number];

export const DEFAULT_LANG: Lang = "en";

/** Address of each page inside its language, and the guide of docs/ it shows. */
const PAGES = {
  home: { en: "", fr: "", doc: null },
  install: { en: "install", fr: "installation", doc: "install" },
  help: { en: "help", fr: "aide", doc: "help" },
  privacy: { en: "privacy", fr: "confidentialite", doc: "privacy" },
  signing: { en: "code-signing", fr: "politique-de-signature", doc: "code-signing" },
  microphone: { en: "choose-microphone", fr: "choisir-le-micro", doc: "choose-microphone" },
  key: { en: "gemini-key", fr: "cle-gemini", doc: "gemini-key" },
  calls: { en: "translate-calls", fr: "traduire-un-appel", doc: "translate-calls" },
  videos: { en: "translate-videos", fr: "traduire-une-video", doc: "translate-videos" },
  games: {
    en: "translate-game-voice-chat",
    fr: "traduire-le-chat-vocal-des-jeux",
    doc: "translate-game-voice-chat",
  },
} as const;

export type PageId = keyof typeof PAGES;

export const isPageId = (id: string): id is PageId => id in PAGES;
export const PAGE_IDS = Object.keys(PAGES).filter(isPageId);

export function slug(page: PageId, lang: Lang): string {
  return PAGES[page][lang];
}

export function path(page: PageId, lang: Lang): string {
  const name = slug(page, lang);
  return name ? `/${lang}/${name}/` : `/${lang}/`;
}

export function otherLang(lang: Lang): Lang {
  return lang === "en" ? "fr" : "en";
}

/** Identifier in the `docs` collection: English has no suffix, as in docs/. */
export function docId(page: PageId, lang: Lang): string | null {
  const name = PAGES[page].doc;
  if (!name) return null;
  return lang === "en" ? name : `${name}.${lang}`;
}

export function pageOfDoc(id: string): { page: PageId; lang: Lang } | null {
  for (const page of PAGE_IDS) {
    for (const lang of LANGS) {
      if (docId(page, lang) === id) return { page, lang };
    }
  }
  return null;
}
