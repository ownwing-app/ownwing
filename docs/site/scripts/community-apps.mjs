// The Community apps catalog: fetched from the Community apps published index into src/data/community-apps.json
// before every dev and build. When the index can't be reached (offline, not published yet, not the
// expected shape) the committed snapshot stays as it is. Point it elsewhere with OWNWING_COMMUNITY_APPS_URL.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";

const url = process.env.OWNWING_COMMUNITY_APPS_URL || "https://store.ownwing.app/index.json";
const file = new URL("../src/data/community-apps.json", import.meta.url);

try {
  const res = await fetch(url, { signal: AbortSignal.timeout(10_000) });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  const index = await res.json();
  if (index?.version !== 1 || !Array.isArray(index.apps)) throw new Error("not a version 1 index");
  const next = JSON.stringify(index, null, 2) + "\n";
  // `generated` changes on every run: only a change in the apps rewrites the snapshot
  let same = false;
  try { same = JSON.stringify(JSON.parse(readFileSync(file, "utf8")).apps) === JSON.stringify(index.apps); } catch {}
  if (!same) writeFileSync(file, next);
  console.log(`store: ${index.apps.length} app${index.apps.length === 1 ? "" : "s"} from ${url}${same ? " (unchanged)" : ""}`);
} catch (e) {
  console.warn(`store: keeping the committed snapshot (${url}: ${e.message})`);
}

// Each app's presentation, the way the stores show apps: <path>/store/listing.json at the commit Community apps pins (the
// feature graphic, the captioned screenshots, light and dark, and what's new; ownwing-app-listing makes it with the
// app) and its pictures, into src/data/listings.json and public/listings/<id>/ (both git-ignored, made before every dev and
// build). An app of this repository is read from this checkout, which is the commit Community apps pins it at; any other
// from its repository's raw files, within limits (a listing of 64 kB, WebP pictures of 1.5 MB, the names the format
// fixes). An app without one, or out of reach, shows its description alone.
const siteTs = readFileSync(new URL("../src/lib/site.ts", import.meta.url), "utf8");
const OWN_REPO = /export const REPO = "([^"]+)"/.exec(siteTs)?.[1];
const checkout = new URL("../../../", import.meta.url);
const pub = new URL("../public/listings/", import.meta.url);
const out = new URL("../src/data/listings.json", import.meta.url);
const MAX_LISTING = 64_000;
const MAX_PICTURE = 1_500_000;
const PLATFORMS = ["web", "iphone", "android"];

const str = (v, max) => (typeof v === "string" && v.trim() && v.length <= max ? v : null);
function rawBase(app) {
  const m = /^https:\/\/github\.com\/([^/]+\/[^/]+?)(?:\.git)?\/?$/.exec(app.repo ?? "");
  return m && /^[0-9a-f]{40}$/.test(app.ref ?? "") ? `https://raw.githubusercontent.com/${m[1]}/${app.ref}/` : null;
}
const sub = (app) => (app.path && app.path !== "." ? `${app.path.replace(/^\/+|\/+$/g, "")}/` : "");
async function read(app, rel, max) {
  if (OWN_REPO && app.repo?.replace(/\/$/, "") === OWN_REPO) {
    const f = new URL(sub(app) + rel, checkout);
    return existsSync(f) ? readFileSync(f) : null;
  }
  const base = rawBase(app);
  if (!base) return null;
  const res = await fetch(base + sub(app) + rel, { signal: AbortSignal.timeout(10_000) });
  if (!res.ok) return null;
  const b = Buffer.from(await res.arrayBuffer());
  return b.length <= max ? b : null;
}
const isWebp = (b) => b && b.length > 12 && b.toString("latin1", 0, 4) === "RIFF" && b.toString("latin1", 8, 12) === "WEBP";

const index = JSON.parse(readFileSync(file, "utf8"));
rmSync(pub, { recursive: true, force: true });
const listings = {};
for (const app of index.apps ?? []) {
  if (!/^[a-z][a-z0-9-]{1,31}$/.test(app.id ?? "")) continue;
  try {
    const raw = await read(app, "store/listing.json", MAX_LISTING);
    if (!raw) continue;
    const l = JSON.parse(raw.toString("utf8"));
    const shots = Array.isArray(l.screenshots) ? l.screenshots.slice(0, 8) : [];
    const dir = new URL(`${app.id}/`, pub);
    mkdirSync(dir, { recursive: true });
    const picture = async (name) => {
      const b = await read(app, `store/${name}`, MAX_PICTURE);
      if (!isWebp(b)) return null;
      writeFileSync(new URL(name, dir), b);
      return `/listings/${app.id}/${name}`;
    };
    const pair = async (stem) => {
      const [light, dark] = await Promise.all([picture(`${stem}-light.webp`), picture(`${stem}-dark.webp`)]);
      return light && dark ? { light, dark } : null;
    };
    const entry = {
      whatsNew: str(l.whatsNew, 500),
      version: str(l.version, 40),
      feature: l.generated ? await pair("feature") : null,
      featureHeadline: str(l.feature?.headline, 48),
      screenshots: [],
    };
    for (const [i, s] of shots.entries()) {
      const p = l.generated && PLATFORMS.includes(s?.platform) ? await pair(`shot-${i + 1}`) : null;
      if (p) entry.screenshots.push({ ...p, platform: s.platform, headline: str(s.headline, 40) ?? "", caption: str(s.caption, 90) ?? "" });
    }
    listings[app.id] = entry;
  } catch (e) {
    console.warn(`store: ${app.id}: no listing pictures (${e.message})`);
  }
}
writeFileSync(out, JSON.stringify(listings, null, 2) + "\n");
const n = Object.values(listings).filter((l) => l.screenshots.length).length;
console.log(`store: ${n} app${n === 1 ? "" : "s"} with a gallery`);
