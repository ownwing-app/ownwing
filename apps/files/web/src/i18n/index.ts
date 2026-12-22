/// <reference types="vite/client" />
// Files' words in the person's language (the ownwing-i18n skill). `runtime.ts` is a copy of
// packages/sdk/typescript/src/i18n.ts kept by `tools/scripts/i18n/i18n build`; the catalogs in ../locales/ are
// written by the same tool, one lazy chunk per language.
//   t("files.empty.drive", "This folder is empty")
// Which language: the account's (once signed in, from /api/me), remembered in this browser so the
// signed-out card speaks it too; else the browser's languages; else English.
import { useSyncExternalStore } from "react";
import { negotiate, translator, type Catalog, type Translator, type Vars } from "./runtime";

export { LOCALES, localeInfo, type LocaleInfo } from "./runtime";

const catalogs = import.meta.glob<Catalog>(["../locales/*.json", "!../locales/en.json"], { import: "default" });
const KEY = "ownwing-locale";
let current: Translator = translator("en");
const listeners = new Set<() => void>();

/** The message for `id` in the page's language, else this English (ICU placeholders from `vars`). */
export const t = (id: string, english: string, vars?: Vars) => current.t(id, english, vars);
/** The page's language: its code, BCP 47 tag, direction, and Intl formatting in it. */
export const tr = () => current;
/** The page's direction, for what the CSS can't mirror alone: Radix menus, hand-placed tiles, arrow keys. */
export const dir = (): "ltr" | "rtl" => current.dir;
export const rtl = () => current.dir === "rtl";

/** The language this browser keeps (a BCP 47 tag), or null: automatic. */
export function storedLocale(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

function store(tag: string | null) {
  try {
    if (tag) localStorage.setItem(KEY, tag);
    else localStorage.removeItem(KEY);
  } catch {
    /* private browsing: this page only */
  }
}

async function apply(code: string) {
  const load = code === "en" ? undefined : catalogs[`../locales/${code}.json`];
  const catalog = load ? await load().catch(() => null) : null;
  current = translator(code, catalog);
  document.documentElement.lang = current.lang;
  document.documentElement.dir = current.dir;
  for (const f of [...listeners]) f();
}

/** Which languages this app speaks besides English: the catalogs it has. */
export const speaks = (code: string) => `../locales/${code}.json` in catalogs;
const wanted = (tag: string | null) => negotiate(tag, navigator.languages, speaks);

/** Before the first render: this browser's copy of the account's choice, else its languages. */
export function initI18n(): Promise<void> {
  return apply(wanted(storedLocale()));
}

/** A new choice (a BCP 47 tag, or null for automatic), kept in this browser and shown at once. */
export async function setLocale(tag: string | null) {
  store(tag);
  const code = wanted(tag);
  if (code !== current.locale) await apply(code);
  else for (const f of [...listeners]) f(); // the same words, another choice: LanguageNotice follows it
}

/** The account's language (`locale` in /api/me, null = automatic) wins over this browser's copy. */
export function followAccount(tag: string | null | undefined) {
  if (tag === undefined || tag === storedLocale()) return;
  void setLocale(tag);
}

/** Called after the language changed. */
export function onLocaleChange(f: () => void) {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
}

/** React: the page's language code; the component draws again when it changes. */
export function useLocale(): string {
  return useSyncExternalStore(onLocaleChange, () => current.locale);
}

/** React: the language the person chose (a BCP 47 tag; null = automatic), spoken here or not. */
export function useChosen(): string | null {
  return useSyncExternalStore(onLocaleChange, storedLocale);
}
