import { existsSync } from "node:fs";
import type { SitemapItem } from "@astrojs/sitemap";
import { docId, LANGS, PAGE_IDS, path } from "../i18n/routes";

const SITE = "https://anyvox.app";
const DOCS = new URL("../../../docs/", import.meta.url);

const written = (id: string | null) => id === null || existsSync(new URL(`${id}.md`, DOCS));

/** Each written page, with the same page in the languages where it is written. */
const pages = new Map(
  PAGE_IDS.flatMap((page) => {
    const links = LANGS.filter((lang) => written(docId(page, lang))).map((lang) => ({
      lang,
      url: SITE + path(page, lang),
    }));
    return links.map(({ url }) => [url, links] as const);
  }),
);

/** The root only redirects, and unwritten pages are not to be indexed. */
export const isListed = (url: string) => pages.has(url);

export function withLanguages(item: SitemapItem): SitemapItem {
  const links = pages.get(item.url) ?? [];
  return links.length > 1 ? { ...item, links } : item;
}
