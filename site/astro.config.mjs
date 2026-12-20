import sitemap from "@astrojs/sitemap";
import { defineConfig } from "astro/config";
import { isListed, withLanguages } from "./src/lib/sitemap.ts";

export default defineConfig({
  site: "https://anyvox.app",
  output: "static",
  trailingSlash: "always",
  integrations: [sitemap({ filter: isListed, serialize: withLanguages })],
  // The content security policy of the server refuses anything inline,
  // including the colours of highlighted code.
  build: { inlineStylesheets: "never" },
  markdown: { syntaxHighlight: false },
  vite: { build: { assetsInlineLimit: 0 } },
});
