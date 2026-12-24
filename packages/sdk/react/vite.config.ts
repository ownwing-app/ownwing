import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { readdirSync, readFileSync } from "node:fs";

// The renderer stands on the SDK's `ui` module (types, validator, expression evaluator): imported
// from its source, so there is one copy and no build step before this one.
const ui = fileURLToPath(new URL("../typescript/src/ui/index.ts", import.meta.url));

// pdf.js draws a PDF's standard fonts (Helvetica, Courier…) from its own font files: served from the app's own
// origin under /assets/ (the only folder the extension host serves), never from a CDN.
const fonts = fileURLToPath(new URL("node_modules/pdfjs-dist/standard_fonts/", import.meta.url));
const pdfFonts = {
  name: "pdf-standard-fonts",
  generateBundle(this: { emitFile: (f: { type: "asset"; fileName: string; source: Uint8Array }) => void }) {
    for (const f of readdirSync(fonts)) if (/\.(pfb|ttf)$/.test(f)) this.emitFile({ type: "asset", fileName: `assets/pdf-fonts/${f}`, source: readFileSync(fonts + f) });
  },
};

export default defineConfig({
  plugins: [react(), pdfFonts],
  resolve: { alias: { "@ownwing/sdk/ui": ui } },
  // the colours are `light-dark()` as written (the room's are set at run time, an ambient screen has a scheme of its own):
  // compiled for older browsers they would all be fixed at the root
  build: { target: "es2022", cssTarget: ["chrome123", "firefox120", "safari17.5"], outDir: "dist", sourcemap: false, assetsInlineLimit: 0 },
  server: { host: "127.0.0.1", port: 5188 },
  test: { environment: "jsdom", include: ["test/**/*.test.{ts,tsx}"], server: { deps: { inline: [/typescript\/src/] } } },
});
