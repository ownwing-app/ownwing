// @ownwing/sdk/ui/host (Node only): serves the prebuilt web renderer (packages/sdk/react's build) from an extension's
// own address, so an extension that describes its screens as data has no web code of its own. The page it
// serves reads `/__ow/config` (which app, its colour, the person, the first screen) and then talks to the
// extension with the session cookie it is already signed in with, exactly as the preview does. `theme` is the
// person's light or dark from OwnWing ID (`system`: the browser's).
//
//   const web = webRenderer({ dir: "web", entry: "/api/ui/home", app: { id: "notes", name: "Notes", color: "#8E5BE8" } });
//   app.get("*", async (c) => (await web.handle(c.req.raw, { person, locale })) ?? c.notFound());   // after your sign-in check
import { readFile, stat } from "node:fs/promises";
import { extname, join, normalize, resolve, sep } from "node:path";

export interface WebApp {
  id: string;
  name: string;
  /** the extension's colour (`launcher.color`): the accent */
  color: string;
  /** the app's mark on its own address (default `/icon.svg`) */
  icon?: string;
}
export interface WebPerson {
  sub: string;
  name: string;
  username: string;
}
export interface WebRendererOptions {
  /** the folder of the build (`packages/sdk/react/dist`, `/app/web` in an image) */
  dir: string;
  /** the manifest's `ui.entry` */
  entry: string;
  /** the manifest's `ui.accessory`: the small screen drawn on every screen of the extension (README § 2.1) */
  accessory?: string;
  app: WebApp;
  /** the install's basemap (a MapLibre style URL) for `map` blocks */
  mapStyle?: string;
}
export interface WebRenderer {
  /** The renderer's answer to `req`, or null when the path isn't one of its own (`/`, `/__ow/config`, its files). Call it
   * after the sign-in check: it serves no person's data, but the page has no use signed out. */
  handle(req: Request, who?: { person?: WebPerson; locale?: string | null; theme?: "light" | "dark" | "system" }): Promise<Response | null>;
}

const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".woff": "font/woff",
  ".json": "application/json",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".txt": "text/plain; charset=utf-8",
};
const COMMON = { "X-Content-Type-Options": "nosniff", "Referrer-Policy": "same-origin" };

export function webRenderer(opts: WebRendererOptions): WebRenderer {
  const root = resolve(opts.dir);
  return {
    async handle(req, who = {}) {
      if (req.method !== "GET" && req.method !== "HEAD") return null;
      const url = new URL(req.url);
      const p = url.pathname;
      if (p === "/__ow/config") {
        const body = JSON.stringify({ entry: opts.entry, accessory: opts.accessory, app: opts.app, person: who.person, locale: who.locale ?? undefined, theme: who.theme, mapStyle: opts.mapStyle });
        return new Response(body, { headers: { ...COMMON, "Content-Type": "application/json", "Cache-Control": "no-store" } });
      }
      const rel = p === "/" || p === "/index.html" ? "index.html" : p.startsWith("/assets/") ? p.slice(1) : null;
      if (!rel) return null;
      const file = join(root, normalize(rel));
      if (file !== root && !file.startsWith(root + sep)) return null;
      try {
        if (!(await stat(file)).isFile()) return null;
        const bytes = await readFile(file);
        const isPage = rel === "index.html";
        return new Response(req.method === "HEAD" ? null : bytes, {
          headers: { ...COMMON, "Content-Type": TYPES[extname(file)] ?? "application/octet-stream", "Cache-Control": isPage ? "no-store" : "public, max-age=31536000, immutable" },
        });
      } catch {
        if (rel === "index.html") {
          return new Response(`The web renderer isn't built: run npm run build in packages/sdk/react and point this at its dist (looked in ${root}).\n`, { status: 503, headers: { ...COMMON, "Content-Type": "text/plain; charset=utf-8" } });
        }
        return null;
      }
    },
  };
}
