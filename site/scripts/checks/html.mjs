/** The HTML pages of the site, as [address, text]. */
export function pages(files) {
  return [...files]
    .filter(([name]) => name.endsWith(".html"))
    .map(([name, content]) => [name.replace(/index\.html$/, ""), content.toString("utf8")]);
}

/** Values of an attribute, for the tags whose name matches. */
export function attributes(html, tag, attribute) {
  const pattern = new RegExp(`<(?:${tag})\\b[^>]*?\\s${attribute}="([^"]*)"`, "g");
  return [...html.matchAll(pattern)].map(([, value]) => value.replace(/&(amp|#38);/g, "&"));
}
