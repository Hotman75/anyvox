import { pages } from "./html.mjs";

/** Pages allowed to have no guide yet. */
const EXPECTED = new Set([]);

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
