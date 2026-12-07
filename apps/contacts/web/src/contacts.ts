// What the screens know about contacts: sorting, A–Z sections, search, labels, dates. The server
// builds `displayName`; sorting follows the person's `sortBy` and is done here too, so an optimistic
// change lands in the right place at once.
import type { Contact, Settings } from "./api";
import { t } from "./i18n";

export const sortKey = (c: Contact, by: Settings["sortBy"]) => {
  const n = c.name;
  const first = by === "family" ? [n.family, n.given, n.middle] : [n.given, n.middle, n.family];
  const key = first.join(" ").trim() || c.company || c.displayName;
  return key.toLocaleLowerCase();
};

export function sortContacts(list: Contact[], by: Settings["sortBy"]) {
  const coll = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
  return [...list].sort((a, b) => coll.compare(sortKey(a, by), sortKey(b, by)) || a.id.localeCompare(b.id));
}

/** The section a contact sits in: its sort key's first letter without accents, or "#". */
export function letterOf(c: Contact, by: Settings["sortBy"]) {
  const first = [...sortKey(c, by).normalize("NFD").replace(/\p{M}/gu, "")][0] ?? "#";
  const up = first.toLocaleUpperCase();
  return /\p{L}/u.test(up) ? up : "#";
}

export interface Section {
  letter: string;
  items: Contact[];
}

export function sections(list: Contact[], by: Settings["sortBy"]): Section[] {
  const out: Section[] = [];
  for (const c of sortContacts(list, by)) {
    const l = letterOf(c, by);
    const last = out[out.length - 1];
    if (last && last.letter === l) last.items.push(c);
    else out.push({ letter: l, items: [c] });
  }
  // "#" goes last, like the phones' lists
  out.sort((a, b) => (a.letter === "#" ? 1 : b.letter === "#" ? -1 : 0));
  return out;
}

const digits = (s: string) => s.replace(/\D/g, "");
const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase();

/** Does a contact match what was typed (every word, in the name, company, emails, phones or notes)? */
export function matches(c: Contact, q: string) {
  const words = plain(q).split(/\s+/).filter(Boolean);
  if (!words.length) return true;
  const n = c.name;
  const hay = plain([c.displayName, n.given, n.family, n.middle, n.nickname, c.company, c.title, ...c.emails.map((e) => e.value), ...c.phones.map((p) => p.value), ...c.groups, c.notes].join(" "));
  const nums = c.phones.map((p) => digits(p.value));
  return words.every((w) => hay.includes(w) || (digits(w).length >= 3 && nums.some((n2) => n2.includes(digits(w)))));
}

export function initialsOf(c: Pick<Contact, "name" | "displayName" | "company">) {
  const g = [...(c.name.given || "")][0];
  const f = [...(c.name.family || "")][0];
  if (g || f) return `${g ?? ""}${f ?? ""}`.toLocaleUpperCase();
  const w = (c.displayName || c.company).split(/\s+/).filter(Boolean);
  return (w.length > 1 ? [w[0], w[w.length - 1]] : w).map((x) => [...x][0]!.toLocaleUpperCase()).join("") || "?";
}

/** A soft colour from a name, the same one everywhere (avatars with no photo). */
export function hueOf(s: string) {
  let h = 0;
  for (const ch of s) h = (h * 31 + ch.codePointAt(0)!) % 360;
  return h;
}

// ---------- labels ----------

export type LabelKind = "phones" | "emails" | "addresses" | "urls" | "dates" | "relations" | "social";

/** The standard labels of each list, as the contract names them; anything else is the person's own text. */
export const LABELS: Record<LabelKind, string[]> = {
  phones: ["mobile", "iphone", "home", "work", "main", "home-fax", "work-fax", "pager", "other"],
  emails: ["home", "work", "other"],
  addresses: ["home", "work", "other"],
  urls: ["homepage", "home", "work", "other"],
  dates: ["anniversary", "other"],
  relations: ["spouse", "partner", "child", "parent", "mother", "father", "sibling", "brother", "sister", "friend", "assistant", "manager", "other"],
  social: [],
};

export function labelName(label: string) {
  switch (label) {
    case "":
      return "";
    case "mobile":
      return t("contacts.label.mobile", "mobile");
    case "iphone":
      return t("contacts.label.iphone", "iPhone");
    case "home":
      return t("contacts.label.home", "home");
    case "work":
      return t("contacts.label.work", "work");
    case "main":
      return t("contacts.label.main", "main");
    case "home-fax":
      return t("contacts.label.home_fax", "home fax");
    case "work-fax":
      return t("contacts.label.work_fax", "work fax");
    case "pager":
      return t("contacts.label.pager", "pager");
    case "other":
      return t("contacts.label.other", "other");
    case "homepage":
      return t("contacts.label.homepage", "homepage");
    case "anniversary":
      return t("contacts.label.anniversary", "anniversary");
    case "spouse":
      return t("contacts.label.spouse", "spouse");
    case "partner":
      return t("contacts.label.partner", "partner");
    case "child":
      return t("contacts.label.child", "child");
    case "parent":
      return t("contacts.label.parent", "parent");
    case "mother":
      return t("contacts.label.mother", "mother");
    case "father":
      return t("contacts.label.father", "father");
    case "sibling":
      return t("contacts.label.sibling", "sibling");
    case "brother":
      return t("contacts.label.brother", "brother");
    case "sister":
      return t("contacts.label.sister", "sister");
    case "friend":
      return t("contacts.label.friend", "friend");
    case "assistant":
      return t("contacts.label.assistant", "assistant");
    case "manager":
      return t("contacts.label.manager", "manager");
    default:
      return label;
  }
}

// ---------- dates ----------

/** A birthday or date as `{y, m, d}`; `y` is null without a year (`--MM-DD`). */
export function parseDate(v: string | null | undefined) {
  if (!v) return null;
  const m = /^(?:(\d{4})-|--)(\d{2})-(\d{2})$/.exec(v);
  return m ? { y: m[1] ? Number(m[1]) : null, m: Number(m[2]), d: Number(m[3]) } : null;
}

export function formatDate(v: string | null | undefined) {
  const p = parseDate(v);
  if (!p) return v ?? "";
  const d = new Date(p.y ?? 2000, p.m - 1, p.d);
  return d.toLocaleDateString(undefined, p.y ? { year: "numeric", month: "long", day: "numeric" } : { month: "long", day: "numeric" });
}

export const pad = (n: number) => String(n).padStart(2, "0");
export const joinDate = (y: number | null, m: number, d: number) => `${y ? String(y).padStart(4, "0") : "-"}-${pad(m)}-${pad(d)}`;

/** The age a birthday with a year makes next time, or null. */
export function turning(v: string | null | undefined, now = new Date()) {
  const p = parseDate(v);
  if (!p || !p.y) return null;
  const had = now.getMonth() + 1 > p.m || (now.getMonth() + 1 === p.m && now.getDate() >= p.d);
  return now.getFullYear() - p.y + (had ? 1 : 0);
}

export function addressLines(a: { street: string; city: string; region: string; postalCode: string; country: string }) {
  return [a.street, [a.city, [a.region, a.postalCode].filter(Boolean).join(" ")].filter(Boolean).join(", "), a.country].filter(Boolean);
}

export const mapsUrl = (a: Parameters<typeof addressLines>[0]) => `https://www.openstreetmap.org/search?query=${encodeURIComponent(addressLines(a).join(", "))}`;

export const blank = (): Contact["name"] => ({ prefix: "", given: "", middle: "", family: "", suffix: "", nickname: "", phoneticGiven: "", phoneticFamily: "" });

/** A group's colour-free identity in the URL. */
export const groupPath = (name: string) => `/group/${encodeURIComponent(name)}`;
