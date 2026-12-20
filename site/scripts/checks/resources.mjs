import { attributes, pages } from "./html.mjs";

const SITE = "https://anyvox.app";
/** `link` tags that load a file, unlike canonical or alternate. */
const LOADING_LINK = /<link\b[^>]*\srel="(?:[^"]*\s)?(?:stylesheet|preload|modulepreload|icon|manifest)"[^>]*>/g;

function srcsets(html) {
  return attributes(html, "img|source", "srcset").flatMap((set) =>
    set.split(",").map((item) => item.trim().split(" ")[0]),
  );
}

function loadedByPage(html) {
  return [
    ...attributes(html, "img|script|source|audio|video|iframe|embed", "src"),
    ...srcsets(html),
    ...(html.match(LOADING_LINK) ?? []).flatMap((tag) => attributes(tag, "link", "href")),
    ...(html.match(/<meta\b[^>]*\sproperty="og:image"[^>]*>/g) ?? []).flatMap((tag) =>
      attributes(tag, "meta", "content"),
    ),
  ];
}

function loadedByStyles(css) {
  const urls = [...css.matchAll(/url\(\s*["']?([^"')]+)["']?\s*\)/g)];
  const imports = [...css.matchAll(/@import\s*["']([^"']+)["']/g)];
  return [...urls, ...imports].map(([, address]) => address).filter((address) => !/^(data:|#)/.test(address));
}

/** Every file a page or a style sheet loads must exist, on the site itself. */
export function checkResources(files) {
  const styles = [...files].filter(([name]) => name.endsWith(".css"));
  const loaded = [
    ...pages(files).map(([name, html]) => [name, loadedByPage(html)]),
    ...styles.map(([name, css]) => [name, loadedByStyles(css.toString("utf8"))]),
  ];
  const errors = loaded.flatMap(([from, addresses]) =>
    addresses.flatMap((address) => {
      const url = new URL(address, SITE + from);
      if (url.origin !== SITE) return [`${from}: third-party file ${address}`];
      return files.has(decodeURIComponent(url.pathname)) ? [] : [`${from}: missing file ${address}`];
    }),
  );
  const withoutSource = pages(files).flatMap(([name, html]) =>
    (html.match(/<img\b[^>]*>/g) ?? [])
      .filter((tag) => !/\ssrc="[^"]+"/.test(tag))
      .map(() => `${name}: image without a source`),
  );
  return [...errors, ...withoutSource];
}
