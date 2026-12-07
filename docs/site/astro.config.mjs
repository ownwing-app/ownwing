// ownwing.app: the landing page and the documentation, rendered from the repo's own docs/.
import { defineConfig } from "astro/config";
import { unified } from "@astrojs/markdown-remark";
import { docLinks } from "./src/lib/remark-doc-links.mjs";

export default defineConfig({
  site: "https://ownwing.app",
  trailingSlash: "always",
  markdown: {
    processor: unified({ remarkPlugins: [docLinks] }),
    // code sits on the same dark terminal as the home page's, in both modes
    shikiConfig: { theme: "github-dark-default" },
  },
  vite: { server: { fs: { allow: [".."] } } },
});
