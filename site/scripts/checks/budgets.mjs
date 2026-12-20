import { gzipSync } from "node:zlib";
import { attributes, pages } from "./html.mjs";

const KB = 1000;
const LIMITS = { html: 15 * KB, css: 12 * KB, js: 3 * KB, total: 350 * KB, requests: 15 };

const COMPRESSED = /\.(html|css|js|svg)$/;
const weight = (name, content) => (COMPRESSED.test(name) ? gzipSync(content).length : content.length);

/** Files a home page loads, images below the fold included. Views of one file count once. */
function loadedFiles(html) {
  const links = html.match(/<link\b[^>]*\srel="(?:stylesheet|preload|icon)"[^>]*>/g) ?? [];
  return new Set([
    ...links.flatMap((tag) => attributes(tag, "link", "href")),
    ...attributes(html, "script|img", "src").map((address) => address.split("#")[0]),
  ]);
}

function measure(html, files) {
  const used = loadedFiles(html);
  const size = { html: gzipSync(html).length, css: 0, js: 0 };
  let total = size.html;
  for (const file of used) {
    const content = files.get(file);
    if (!content) continue; // Reported by the link check.
    const bytes = weight(file, content);
    total += bytes;
    if (file.endsWith(".css")) size.css += bytes;
    if (file.endsWith(".js")) size.js += bytes;
  }
  return { ...size, total, requests: used.size + 1 };
}

/** Weight of each home page against the limits. */
export function checkBudgets(files) {
  return pages(files)
    .filter(([name]) => /^\/[a-z]{2}\/$/.test(name))
    .flatMap(([name, html]) => {
      const measured = measure(html, files);
      console.log(name, JSON.stringify(measured));
      return Object.entries(LIMITS)
        .filter(([key, limit]) => measured[key] > limit)
        .map(([key, limit]) => `${name}: ${key} is ${measured[key]}, limit ${limit}`);
    });
}
