import { pages } from "./html.mjs";

const RULES = [
  [/<style\b/i, "inline <style>"],
  [/<[^>]+\sstyle="/i, "style attribute"],
  [/<script\b(?![^>]*\ssrc=)/i, "inline <script>"],
  [/<[^>]+\son[a-z]+="/i, "event attribute"],
];

/** The content security policy refuses inline scripts and styles. */
export function checkInline(files) {
  return pages(files).flatMap(([name, html]) =>
    RULES.filter(([pattern]) => pattern.test(html)).map(([, label]) => `${name}: ${label}`),
  );
}
