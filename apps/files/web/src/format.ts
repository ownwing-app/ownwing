// Sizes, dates and words, in the person's language (Intl for every number and date: never text).
import type { Kind, Node } from "./api";
import { t, tr } from "./i18n";

/** Intl formatters are slow to make and a list uses thousands: one per language and options. */
const cache = new Map<string, unknown>();
function memo<T>(key: string, make: (lang: string) => T): T {
  const lang = tr().lang;
  const k = `${lang}|${key}`;
  let v = cache.get(k) as T | undefined;
  if (v === undefined) {
    v = make(lang);
    cache.set(k, v);
  }
  return v;
}

export const collate = (a: string, b: string) => memo("collator", (l) => new Intl.Collator(l, { numeric: true, sensitivity: "base" })).compare(a, b);

const UNITS = ["kilobyte", "megabyte", "gigabyte", "terabyte", "petabyte"] as const;

/** "999 byte", "1.5 kB", "12 MB" (decimal units, as Finder shows them), written by Intl. */
export function bytes(n: number): string {
  let unit: string = "byte";
  let v = n;
  if (n >= 1000) {
    let i = -1;
    do {
      v /= 1000;
      i++;
    } while (v >= 1000 && i < UNITS.length - 1);
    unit = UNITS[i];
  }
  const digits = unit === "byte" || v >= 100 ? 0 : 1;
  return memo(`${unit}|${digits}`, (l) => new Intl.NumberFormat(l, { style: "unit", unit, unitDisplay: "short", maximumFractionDigits: digits })).format(v);
}

const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();
const fmt = (key: string, o: Intl.DateTimeFormatOptions) => memo(key, (l) => new Intl.DateTimeFormat(l, o));

/** "14:05", "Yesterday", "12 Nov", "3 Jan 2024". */
export function when(ms: number): string {
  if (!ms) return "";
  const d = new Date(ms);
  const now = new Date();
  if (sameDay(d, now)) return fmt("time", { hour: "numeric", minute: "2-digit" }).format(d);
  const y = new Date(now);
  y.setDate(now.getDate() - 1);
  if (sameDay(d, y)) return t("files.when.yesterday", "Yesterday");
  if (d.getFullYear() === now.getFullYear()) return fmt("daymonth", { day: "numeric", month: "short" }).format(d);
  return fmt("full", { day: "numeric", month: "short", year: "numeric" }).format(d);
}

export const longDate = (ms: number) =>
  ms ? fmt("long", { weekday: "long", day: "numeric", month: "long", year: "numeric", hour: "numeric", minute: "2-digit" }).format(new Date(ms)) : "";

/** A snapshot's day (`2026-12-01`): "Tuesday, 1 December 2026". */
export const dayName = (day: string) => fmt("dayfull", { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(new Date(`${day}T12:00:00`));

export const itemCount = (count: number) => t("files.count.items", "{count, plural, one {# item} other {# items}}", { count });
export const fileCount = (count: number) => t("files.count.files", "{count, plural, one {# file} other {# files}}", { count });
export const folderCount = (count: number) => t("files.count.folders", "{count, plural, one {# folder} other {# folders}}", { count });

/** The family's name: "Image", "Spreadsheet"… */
export function kindName(kind: Kind): string {
  switch (kind) {
    case "folder":
      return t("files.kind.folder", "Folder");
    case "image":
      return t("files.kind.image", "Image");
    case "video":
      return t("files.kind.video", "Video");
    case "audio":
      return t("files.kind.audio", "Audio");
    case "pdf":
      return t("files.kind.pdf", "PDF");
    case "doc":
      return t("files.kind.doc", "Document");
    case "sheet":
      return t("files.kind.sheet", "Spreadsheet");
    case "slides":
      return t("files.kind.slides", "Presentation");
    case "text":
      return t("files.kind.text", "Text");
    case "code":
      return t("files.kind.code", "Code");
    case "archive":
      return t("files.kind.archive", "Archive");
    default:
      return t("files.kind.other", "File");
  }
}

/** "Image · JPEG" for the details pane. */
export function kindLabel(n: Node): string {
  if (n.folder) return kindName("folder");
  const ext = n.name.includes(".") ? n.name.split(".").pop()!.toUpperCase() : "";
  const kind = kindName(n.kind);
  return ext && ext.length <= 5 && ext !== kind.toUpperCase() ? t("files.kind.with_type", "{kind} · {type}", { kind, type: ext }) : kind;
}

/** Natural order, folders first: "Scan 2" before "Scan 10". */
export type SortKey = "name" | "mtime" | "size" | "kind";
export function sortNodes(items: Node[], key: SortKey, desc: boolean): Node[] {
  const dir = desc ? -1 : 1;
  return [...items].sort((a, b) => {
    if (a.folder !== b.folder) return a.folder ? -1 : 1;
    let c = 0;
    if (key === "mtime") c = a.mtime - b.mtime;
    else if (key === "size") c = a.size - b.size;
    else if (key === "kind") c = collate(a.kind, b.kind);
    return (c || collate(a.name, b.name)) * (key === "name" ? dir : c ? dir : 1);
  });
}

/** "Good morning", "Good afternoon" or "Good evening" (from 18:00, and before 4:00), in the page's language. */
export function greeting(d = new Date()): string {
  const h = d.getHours();
  if (h >= 18 || h < 4) return t("files.home.greeting.good_evening", "Good evening");
  return h < 12 ? t("files.home.greeting.good_morning", "Good morning") : t("files.home.greeting.good_afternoon", "Good afternoon");
}
