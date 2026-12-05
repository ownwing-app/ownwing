import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";

// the repo's docs/ is the one source: the site renders it as it is
export const collections = {
  docs: defineCollection({ loader: glob({ pattern: "*.md", base: ".." }) }),
};
