/// <reference types="vite/client" />
// The renderer's own words (offline banner, "Update", validation messages, OK, Cancel) in the
// person's language (ownwing-i18n skill); a document's text is never translated here (packages/contracts/ui
// README § 10). `runtime.ts` is a copy of packages/sdk/typescript/src/i18n.ts kept by `tools/scripts/i18n/i18n
// build`; the catalogs in ../locales/ are written by the same tool, one lazy chunk per language.
//   t("ui.offline.banner", "Offline · updated {time}", { time })
import { negotiate, translator, type Catalog, type Speaks, type Translator, type Vars } from "./runtime.ts";

const catalogs = import.meta.glob<Catalog>(["../locales/*.json", "!../locales/en.json"], { import: "default" });
let current: Translator = translator("en");

/** The message for `id` in the renderer's language, else this English (ICU placeholders from `vars`). */
export const t = (id: string, english: string, vars?: Vars) => current.t(id, english, vars);
/** The renderer's language: its code, BCP 47 tag, direction, and Intl formatting in it. */
export const tr = () => current;

/** The language of an extension's screens: the one the person chose (a BCP 47 tag) or, with none, the browser's
 * first, among those the extension `speaks`; else English. The renderer's words and formats follow it, so a
 * page is in one language. */
export const screenLocale = (chosen: string | null | undefined, speaks: Speaks): string => negotiate(chosen, typeof navigator === "undefined" ? [] : navigator.languages, speaks);

/** Switches to the language `code`; the English shows until its catalog arrives (or when the renderer has none). */
export async function setLocale(code: string): Promise<Translator> {
  const load = code === "en" ? undefined : catalogs[`../locales/${code}.json`];
  const catalog = load ? await load().catch(() => null) : null;
  current = translator(code, catalog);
  return current;
}
