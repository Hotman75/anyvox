import { pages } from "./html.mjs";

/** Pages whose guide is still to be written. Remove each one as its guide arrives. */
const EXPECTED = new Set([
  "/en/install/",
  "/en/help/",
  "/en/privacy/",
  "/fr/aide/",
  "/fr/confidentialite/",
]);

/** Unwritten pages: the expected ones only block the opening, any other is a lost guide. */
export function checkPending(files, strict) {
  const pending = pages(files)
    .filter(([, html]) => html.includes("data-pending"))
    .map(([name]) => name);
  const errors = pending.filter((name) => strict || !EXPECTED.has(name));
  for (const name of pending) {
    if (!errors.includes(name)) console.warn(`warning: ${name}: page not written yet`);
  }
  return errors.map((name) => `${name}: page without its guide`);
}
