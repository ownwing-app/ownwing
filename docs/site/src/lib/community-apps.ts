// The Community apps catalog as the site uses it: src/data/community-apps.json (scripts/community-apps.mjs fetches
// the Community apps index into it before every dev and build), plus the small helpers its pages share.
import { roles } from "../../../brand/system/styles.mjs";
import data from "../data/community-apps.json";
import listingData from "../data/listings.json";

import { COMMUNITY_REPO } from "./site";
export { COMMUNITY_REPO };

export type CommunityApp = {
  id: string;
  name: string;
  summary: string;
  description?: string;
  repo: string;
  ref: string;
  path?: string;
  author: { name: string; github?: string };
  license: string;
  categories?: string[];
  needs?: string[];
  icon?: string;
  color?: string;
  version?: string;
  scopes?: string[];
  roles?: Record<string, string> | (string | { id: string; description?: string })[];
  platforms?: string[];
  requests?: string[] | Record<string, unknown>;
};

// an app's presentation (its store/listing.json and pictures, src/data/listings.json, made by scripts/community-apps.mjs)
export type Picture = { light: string; dark: string };
export type Listing = {
  whatsNew: string | null;
  version: string | null;
  feature: Picture | null;
  featureHeadline: string | null;
  screenshots: (Picture & { platform: string; headline: string; caption: string })[];
};
const listings = listingData as Record<string, Listing>;
export const listingOf = (a: CommunityApp): Listing | null => listings[a.id] ?? null;

export const apps: CommunityApp[] = [...(data.apps as CommunityApp[])].sort((a, b) => a.name.localeCompare(b.name));

export const PLATFORMS: Record<string, string> = { web: "Web", iphone: "iPhone", android: "Android" };

const WORDS: Record<string, string> = { "docker-socket": "The Docker socket: full control of this machine's containers" };
export const needLabel = (n: string) => WORDS[n] ?? n.replace(/[-_]/g, " ");

export const categoryLabel = (c: string) => c.charAt(0).toUpperCase() + c.slice(1).replace(/[-_]/g, " ");

// where the app's source is, at the exact commit Community apps lists
export function sourceUrl(a: CommunityApp) {
  const sub = a.path && a.path !== "." ? `/${a.path.replace(/^\/+|\/+$/g, "")}` : "";
  return `${a.repo.replace(/\/$/, "")}/tree/${a.ref}${sub}`;
}
export const issuesUrl = (a: CommunityApp) => `${a.repo.replace(/\/$/, "")}/issues`;

// what the app asks of the machine: each key of `requests` becomes a titled list
const REQUEST_TITLES: Record<string, string> = {
  mounts: "Folders it can read and write",
  ports: "Ports it opens on the machine",
  devices: "Devices it uses",
  privileged: "Runs privileged",
  dockerSocket: "The Docker socket",
  networks: "Networks it joins",
  capabilities: "Extra Linux capabilities",
};
export function roleRows(a: CommunityApp): { id: string; description: string }[] {
  const r = a.roles ?? [];
  if (!Array.isArray(r)) return Object.entries(r).map(([id, description]) => ({ id, description: String(description ?? "") }));
  return r.map((x) => (typeof x === "string" ? { id: x, description: "" } : { id: x.id, description: x.description ?? "" }));
}

// `requests` is a list of sentences (inline Markdown), or an object of titled lists
export function requestRows(a: CommunityApp): { title: string; items: string[] }[] {
  const r = a.requests;
  if (Array.isArray(r)) return r.length ? [{ title: "On your machine", items: r.map((i) => inline(String(i))) }] : [];
  return Object.entries(r ?? {}).flatMap(([k, v]) => {
    const items = Array.isArray(v) ? v.map(String) : v === true ? ["Yes"] : typeof v === "string" || typeof v === "number" ? [String(v)] : [];
    if (!items.length) return [];
    return [{ title: REQUEST_TITLES[k] ?? categoryLabel(k), items: items.map(inline) }];
  });
}

// ── Markdown, safely: the description comes from a third party, so every character is escaped first
// and only a few shapes are turned back into markup (paragraphs, lists, bold, italic, code, and
// http(s) links, which open as plain external links).
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
function inline(raw: string) {
  const codes: string[] = [];
  let s = esc(raw).replace(/`([^`]+)`/g, (_, c) => `\u0000${codes.push(`<code>${c}</code>`) - 1}\u0000`);
  s = s
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" rel="noopener nofollow ugc">$1</a>')
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[\s(])\*([^*\s][^*]*)\*/g, "$1<em>$2</em>");
  return s.replace(/\u0000(\d+)\u0000/g, (_, i) => codes[+i]);
}
export function markdown(src = "") {
  const out: string[] = [];
  for (const block of src.replace(/\r/g, "").trim().split(/\n{2,}/)) {
    const lines = block.split("\n");
    const head = /^(#{1,6})\s+(.*)$/.exec(lines[0]);
    if (lines.every((l) => /^\s*[-*]\s+/.test(l))) {
      out.push(`<ul>${lines.map((l) => `<li>${inline(l.replace(/^\s*[-*]\s+/, ""))}</li>`).join("")}</ul>`);
    } else if (lines.every((l) => /^\s*\d+[.)]\s+/.test(l))) {
      out.push(`<ol>${lines.map((l) => `<li>${inline(l.replace(/^\s*\d+[.)]\s+/, ""))}</li>`).join("")}</ol>`);
    } else if (head && lines.length === 1) {
      out.push(`<h3>${inline(head[2])}</h3>`);
    } else if (block) {
      out.push(`<p>${inline(lines.join(" "))}</p>`);
    }
  }
  return out.join("");
}

const colours = (a: Pick<CommunityApp, "color">) => roles(a.color && /^#[0-9a-f]{6}$/i.test(a.color) ? a.color : undefined);

/** Community apps' own room: the pale sky, where Tap's blue crest and belt can be seen */
const sky = colours({ color: "#A9C4FF" });
export const SKY = { paint: sky.paint as [string, string], style: `--room:light-dark(${sky.paint.join(",")});--on-room:light-dark(${sky.on.join(",")})` };

/** what a page or a card about an app stands on: the app's pale colour, with ink on it. Its logo and its painted screens are
 *  in the full colour, and a colour never sits on itself (docs/brand/system/book/3-colour.md) */
export function roomOf(a: Pick<CommunityApp, "color">) {
  const r = colours(a);
  return { paint: r.soft as [string, string], style: `--room:light-dark(${r.soft.join(",")});--on-room:var(--ink);--piece:${r.piece}` };
}
