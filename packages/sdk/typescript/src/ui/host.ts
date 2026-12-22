// @ownwing/sdk/ui/host (Node only): serves the prebuilt web renderer (packages/sdk/react's build) from an extension's
// own address, so an extension that describes its screens as data has no web code of its own. The page it
// serves reads `/__ow/config` (which app, its colour, the person, the first screen) and then talks to the
// extension with the session cookie it is already signed in with, exactly as the preview does; `notifications`
// adds a Notifications place to its frame, read through the extension's own `/api/notifications` relay. `theme` is the
// person's light or dark from OwnWing (`system`: the browser's).
//
//   const web = webRenderer({ dir: "web", entry: "/api/ui/home", app: { id: "notes", name: "Notes", color: "#8E5BE8", languages: manifest.languages } });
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
  /** what it speaks besides English: the manifest's `languages` (BCP 47 tags; absent: English only). Someone who
   * chose another language gets the screens in English and a notice */
  languages?: readonly string[];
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
  /** the manifest's `ui.live`: the live document's path (README § 2.2); the page fetches it for the tab's title and the alerts */
  live?: string;
  /** it posts notifications (the manifest has `notifications`): the frame gets its Notifications place, read from
   * `/api/notifications` (`notificationsRoutes` of `@ownwing/sdk/notify`; packages/contracts/notifications/README.md) */
  notifications?: boolean;
  app: WebApp;
  /** the install's basemap (a MapLibre style URL) for `map` blocks; its origin joins the CSP's `connect-src` */
  mapStyle?: string;
  /** other origins the page may fetch from (a basemap's tiles and fonts on another host), for the CSP's `connect-src` */
  connect?: string[];
}
export interface WebRenderer {
  /** The renderer's answer to `req`, or null when the path isn't one of its own (`/`, `/__ow/config`, `/__ow/sw.js`, its files). Call it
   * after the sign-in check: it serves no person's data, but the page has no use signed out. */
  handle(req: Request, who?: { person?: WebPerson; locale?: string | null; theme?: "light" | "dark" | "system" }): Promise<Response | null>;
  /** the page's Content-Security-Policy ([`rendererCsp`] of these options): give the extension's other answers the same */
  csp: string;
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
  ".wasm": "application/wasm",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".txt": "text/plain; charset=utf-8",
};
/** The renderer's Content-Security-Policy: its own scripts only (no inline script, no eval; WebAssembly for
 * pdf.js), its own connections plus the basemap's origin and `connect`, images and media from itself, `data:` and
 * `blob:` (a screen's images are paths on the extension or data images, README § 1.4), workers from itself or
 * `blob:` (pdf.js, MapLibre); never framed by another site, no plugins, no other base, forms only to itself. */
export function rendererCsp(opts: { mapStyle?: string; connect?: string[] } = {}): string {
  const origins = new Set<string>();
  for (const u of [opts.mapStyle, ...(opts.connect ?? [])]) {
    if (!u) continue;
    try {
      const o = new URL(u).origin;
      if (o.startsWith("https://") || o.startsWith("http://")) origins.add(o);
    } catch {
      /* not a URL: nothing to allow */
    }
  }
  const connect = ["'self'", ...origins].join(" ");
  return `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self' data:; connect-src ${connect}; worker-src 'self' blob:; manifest-src 'self'; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'`;
}
/** The policy of a renderer with no basemap. */
export const RENDERER_CSP = rendererCsp();

export function webRenderer(opts: WebRendererOptions): WebRenderer {
  const root = resolve(opts.dir);
  const csp = rendererCsp(opts);
  const COMMON = { "X-Content-Type-Options": "nosniff", "Referrer-Policy": "same-origin", "Content-Security-Policy": csp };
  return {
    csp,
    async handle(req, who = {}) {
      if (req.method !== "GET" && req.method !== "HEAD") return null;
      const url = new URL(req.url);
      const p = url.pathname;
      if (p === "/__ow/config") {
        const body = JSON.stringify({ entry: opts.entry, accessory: opts.accessory, live: opts.live, notifications: opts.notifications || undefined, app: opts.app, person: who.person, locale: who.locale ?? undefined, theme: who.theme, mapStyle: opts.mapStyle });
        return new Response(body, { headers: { ...COMMON, "Content-Type": "application/json", "Cache-Control": "no-store" } });
      }
      if (p === "/__ow/sw.js") {
        // the renderer's service worker (the alerts' notifications, README § 2.2), when its build has one beside index.html
        try {
          const bytes = await readFile(join(root, "sw.js"));
          return new Response(req.method === "HEAD" ? null : bytes, {
            headers: { ...COMMON, "Content-Type": "text/javascript", "Cache-Control": "no-cache", "Service-Worker-Allowed": "/" },
          });
        } catch {
          return null;
        }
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
