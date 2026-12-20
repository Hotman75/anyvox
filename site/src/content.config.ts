import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";

// The guides live in docs/, at the root of the repository: GitHub and the site
// show the same files.
const docs = defineCollection({
  loader: glob({
    base: "../docs",
    pattern: "*.md",
    generateId: ({ entry }) => entry.replace(/\.md$/, ""),
  }),
});

export const collections = { docs };
