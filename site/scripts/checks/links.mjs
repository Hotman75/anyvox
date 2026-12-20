import { existsSync } from "node:fs";
import path from "node:path";
import { attributes, pages } from "./html.mjs";

const SITE = "https://anyvox.app";
const REPOSITORY_FILES = "https://github.com/Hotman75/anyvox/blob/main/";
const REPOSITORY_ROOT = path.join(import.meta.dirname, "..", "..", "..");
/** Answered by the web server, not by a file. */
const SERVER_ROUTES = new Set(["/download"]);

function brokenRepositoryLink(link) {
  if (!link.startsWith(REPOSITORY_FILES)) return false;
  const file = decodeURIComponent(link.slice(REPOSITORY_FILES.length).split("#")[0]);
  return !existsSync(path.join(REPOSITORY_ROOT, file));
}

/** Every link to the site or to a file of the repository must lead somewhere. */
export function checkLinks(files) {
  const html = new Map(pages(files));
  const errors = [];
  for (const [page, text] of html) {
    for (const link of attributes(text, "a|link", "href")) {
      const url = new URL(link, SITE + page);
      if (brokenRepositoryLink(link)) errors.push(`${page}: no such file in the repository ${link}`);
      if (url.origin !== SITE || SERVER_ROUTES.has(url.pathname)) continue;
      const target = html.get(url.pathname);
      if (!target && !files.has(url.pathname)) errors.push(`${page}: broken link ${link}`);
      const anchor = decodeURIComponent(url.hash.slice(1));
      if (anchor && !target?.includes(`id="${anchor}"`)) errors.push(`${page}: missing anchor ${link}`);
    }
  }
  return errors;
}
