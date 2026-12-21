import { pages } from "./html.mjs";

const RULES = [
  [/<style\b/i, "inline <style>"],
  [/<[^>]+\sstyle="/i, "style attribute"],
  // A JSON-LD data block is never run, so the policy does not apply to it.
  [/<script\b(?![^>]*\s(?:src=|type="application\/ld\+json"))/i, "inline <script>"],
  [/<[^>]+\son[a-z]+="/i, "event attribute"],
];

/** The content security policy refuses inline scripts and styles. */
export function checkInline(files) {
  return pages(files).flatMap(([name, html]) =>
    RULES.filter(([pattern]) => pattern.test(html)).map(([, label]) => `${name}: ${label}`),
  );
}
