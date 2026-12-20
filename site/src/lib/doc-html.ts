import { pageOfDoc, path } from "../i18n/routes";
import { REPOSITORY } from "./release";

/** Address on the site, or on GitHub, of a link written for docs/ on GitHub. */
function siteHref(href: string): string {
  if (/^([a-z]+:|#|\/)/i.test(href)) return href;
  const [file = "", anchor] = href.split("#");
  const hash = anchor ? `#${anchor}` : "";
  const target = pageOfDoc(file.replace(/\.md$/, ""));
  if (target) return path(target.page, target.lang) + hash;
  const { pathname } = new URL(file, "https://docs.invalid/docs/");
  return `${REPOSITORY}/blob/main${pathname}${hash}`;
}

/** HTML of a guide, adapted to the site. `tableLabel` names the scrolling tables. */
export function docHtml(html: string, tableLabel: string): string {
  return (
    html
      .replace(
        /(<a\b[^>]*?\bhref=")([^"]*)"/g,
        (_, before: string, href: string) => `${before}${siteHref(href)}"`,
      )
      // The header already links to the other language: drop the link under the title.
      .replace(/^(\s*<h1\b[^>]*>.*?<\/h1>\s*)<p><em><a [^>]*>[^<]*<\/a><\/em><\/p>\s*/s, "$1")
      // Wide tables scroll inside their frame, which must be reachable by keyboard.
      .replace(/<table>/g, `<div class="table" role="region" aria-label="${tableLabel}" tabindex="0"><table>`)
      .replace(/<\/table>/g, "</table></div>")
      // French punctuation stays on the line of the word it follows.
      .replace(/ (?=[:;?!»])/g, "\u00a0")
      .replace(/« /g, "«\u00a0")
  );
}
