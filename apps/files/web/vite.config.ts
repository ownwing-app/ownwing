import { cpSync, existsSync, createReadStream } from "node:fs";
import { join, normalize } from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

// pdf.js's fonts, character maps and decoders, served from /pdfjs/ (copied into the build; in
// development read from node_modules). Nothing comes from a CDN.
const PDFJS = join(import.meta.dirname, "node_modules/pdfjs-dist");
const PDF_DIRS = ["cmaps", "standard_fonts", "wasm"];
function pdfjsAssets(): Plugin {
  let outDir = "dist";
  return {
    name: "files-pdfjs-assets",
    configResolved(c) {
      outDir = c.build.outDir;
    },
    configureServer(server) {
      server.middlewares.use("/pdfjs", (req, res, next) => {
        const rel = normalize(decodeURIComponent((req.url ?? "").split("?")[0])).replace(/^(\.\.[/\\])+/, "");
        const file = join(PDFJS, rel);
        if (!file.startsWith(PDFJS) || !PDF_DIRS.some((d) => rel.startsWith(`/${d}/`)) || !existsSync(file)) return next();
        createReadStream(file).pipe(res);
      });
    },
    closeBundle() {
      for (const d of PDF_DIRS) if (existsSync(join(PDFJS, d))) cpSync(join(PDFJS, d), join(outDir, "pdfjs", d), { recursive: true });
    },
  };
}

// Dev: proxies the API to a local Files (scripts/dev-server.sh, :8099). Production: static files served by axum.
export default defineConfig({
  plugins: [react(), pdfjsAssets()],
  server: {
    port: 5179,
    host: "127.0.0.1",
    proxy: { "/api": "http://127.0.0.1:8099", "^/t/": "http://127.0.0.1:8099", "/auth": "http://127.0.0.1:8099" },
  },
  build: { target: "es2022", sourcemap: false, assetsInlineLimit: 0 },
  worker: { format: "es" },
});
