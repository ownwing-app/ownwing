// OwnWing's translation runtime: ICU MessageFormat (the part OwnWing uses) over flat JSON catalogs,
// Intl for numbers, dates, lists and relative times. One file, no dependencies, safe in a browser
// and in Node. The canonical copy is packages/sdk/typescript/src/i18n.ts (`@ownwing/sdk/i18n`);
// `tools/scripts/i18n/i18n build` copies it verbatim into apps that can't import the SDK
// (tools/i18n/apps.json `runtime`). Edit it only here. The ownwing-i18n skill explains the whole system.
//
//   const tr = translator(negotiate(claimLocale, parseAcceptLanguage(header)), catalogs[code]);
//   tr.t("pomodoro.task.for", "for {task}", { task })
//   tr.t("pomodoro.count", "{count, plural, one {# round} other {# rounds}}", { count: 3 })
//
// The English text sits in the code: `tools/scripts/i18n/i18n extract` copies it into the app's en.json,
// and it is what shows when a language has no translation for that id yet.

export type Dir = "ltr" | "rtl";
export type LocaleInfo = { code: string; bcp47: string; name: string; dir: Dir; fallback?: string; aliases: readonly string[] };
/** A language's catalog: id → ICU message. The ids an app uses, built by `tools/scripts/i18n/i18n build`. */
export type Catalog = Readonly<Record<string, string>>;
export type Vars = Readonly<Record<string, unknown>>;

// <locales> written by tools/scripts/i18n/i18n build from tools/i18n/locales.json: code, BCP 47, native name, direction, fallback, aliases
const TABLE: readonly (readonly [string, string, string, Dir, string, string])[] = [
  ["en", "en", "English", "ltr", "", "en-us"],
  ["ar", "ar", "العربية", "rtl", "en", ""],
  ["ast", "ast", "Asturianu", "ltr", "en", ""],
  ["be", "be", "Беларуская", "ltr", "en", ""],
  ["bg", "bg", "Български", "ltr", "en", ""],
  ["ca", "ca", "Català", "ltr", "en", ""],
  ["cs", "cs", "Čeština", "ltr", "en", ""],
  ["da", "da", "Dansk", "ltr", "en", ""],
  ["de", "de", "Deutsch (Du)", "ltr", "en", ""],
  ["de_DE", "de-DE", "Deutsch (Sie)", "ltr", "de", ""],
  ["el", "el", "Ελληνικά", "ltr", "en", ""],
  ["en_GB", "en-GB", "English (UK)", "ltr", "en", "en-au en-nz en-ie en-za en-in"],
  ["es", "es", "Español", "ltr", "en", ""],
  ["es_MX", "es-MX", "Español (México)", "ltr", "es", "es-419 es-us es-ar es-co es-cl es-pe es-ve"],
  ["et_EE", "et-EE", "Eesti", "ltr", "en", "et"],
  ["eu", "eu", "Euskara", "ltr", "en", ""],
  ["fa", "fa", "فارسی", "rtl", "en", ""],
  ["fi", "fi", "Suomi", "ltr", "en", ""],
  ["fr", "fr", "Français", "ltr", "en", ""],
  ["ga", "ga", "Gaeilge", "ltr", "en", ""],
  ["gl", "gl", "Galego", "ltr", "en", ""],
  ["hr", "hr", "Hrvatski", "ltr", "en", ""],
  ["hu", "hu", "Magyar", "ltr", "en", ""],
  ["id", "id", "Bahasa Indonesia", "ltr", "en", "in"],
  ["is", "is", "Íslenska", "ltr", "en", ""],
  ["it", "it", "Italiano", "ltr", "en", ""],
  ["ja", "ja", "日本語", "ltr", "en", ""],
  ["ka", "ka", "ქართული", "ltr", "en", ""],
  ["ko", "ko", "한국어", "ltr", "en", ""],
  ["lo", "lo", "ລາວ", "ltr", "en", ""],
  ["lt_LT", "lt-LT", "Lietuvių", "ltr", "en", "lt"],
  ["mk", "mk", "Македонски", "ltr", "en", ""],
  ["mn", "mn", "Монгол", "ltr", "en", ""],
  ["nb", "nb", "Norsk bokmål", "ltr", "en", "no nn"],
  ["nl", "nl", "Nederlands", "ltr", "en", ""],
  ["pl", "pl", "Polski", "ltr", "en", ""],
  ["pt_BR", "pt-BR", "Português (Brasil)", "ltr", "en", "pt"],
  ["pt_PT", "pt-PT", "Português (Portugal)", "ltr", "pt_BR", "pt-ao pt-mz"],
  ["ro", "ro", "Română", "ltr", "en", ""],
  ["ru", "ru", "Русский", "ltr", "en", ""],
  ["sk", "sk", "Slovenčina", "ltr", "en", ""],
  ["sl", "sl", "Slovenščina", "ltr", "en", ""],
  ["sr", "sr", "Српски", "ltr", "en", ""],
  ["sv", "sv", "Svenska", "ltr", "en", ""],
  ["sw", "sw", "Kiswahili", "ltr", "en", ""],
  ["th", "th", "ไทย", "ltr", "en", ""],
  ["tr", "tr", "Türkçe", "ltr", "en", ""],
  ["ug", "ug", "ئۇيغۇرچە", "rtl", "en", ""],
  ["uk", "uk", "Українська", "ltr", "en", ""],
  ["uz", "uz", "Oʻzbekcha", "ltr", "en", ""],
  ["vi", "vi", "Tiếng Việt", "ltr", "en", ""],
  ["zh_CN", "zh-Hans-CN", "简体中文", "ltr", "en", "zh-cn zh-sg zh-hans zh"],
  ["zh_HK", "zh-Hant-HK", "繁體中文（香港）", "ltr", "zh_TW", "zh-hk zh-mo"],
  ["zh_TW", "zh-Hant-TW", "繁體中文（台灣）", "ltr", "en", "zh-tw zh-hant"],
];
// </locales>

/** Every language OwnWing knows (its name, direction, plural forms), English first, as tools/i18n/locales.json
 * lists them. Which of them an app speaks is another matter: the catalogs it has. */
export const LOCALES: readonly LocaleInfo[] = TABLE.map(([code, bcp47, name, dir, fallback, aliases]) => ({
  code, bcp47, name, dir, fallback: fallback || undefined, aliases: aliases ? aliases.split(" ") : [],
}));
export const SOURCE_LOCALE = "en";

const byTag = new Map<string, string>();
for (const l of LOCALES) for (const k of [l.code, l.bcp47, ...l.aliases]) byTag.set(k.replace(/_/g, "-").toLowerCase(), l.code);

/** A language by its code (`pt_BR`); English for anything unknown. */
export function localeInfo(code: string | null | undefined): LocaleInfo {
  return LOCALES.find((l) => l.code === code) ?? LOCALES[0]!;
}

/** The supported language a BCP 47 tag (or a code) picks, or null: `de-AT` → `de`, `zh-Hant` →
 * `zh_TW`, `pt` → `pt_BR`, `de-DE` → `de_DE` (formal German, as Nextcloud does). */
export function matchLocale(tag: string | null | undefined): string | null {
  if (typeof tag !== "string") return null;
  let t = tag.trim().replace(/_/g, "-").toLowerCase().split(/-[utx]-/)[0];
  while (t) {
    const hit = byTag.get(t);
    if (hit) return hit;
    const cut = t.lastIndexOf("-");
    if (cut < 0) break;
    t = t.slice(0, cut);
  }
  return null;
}

/** An Accept-Language header's tags, most wanted first (`*` and q=0 dropped). */
export function parseAcceptLanguage(header: string | null | undefined): string[] {
  if (!header) return [];
  return header
    .split(",")
    .map((part, i) => {
      const [tag = "", ...params] = part.trim().split(";");
      const q = params.map((p) => p.trim()).find((p) => p.startsWith("q="));
      return { tag: tag.trim(), q: q ? Number(q.slice(2)) : 1, i };
    })
    .filter((x) => x.tag && x.tag !== "*" && x.q > 0)
    .sort((a, b) => b.q - a.q || a.i - b.i)
    .map((x) => x.tag);
}

/** Which languages an app speaks besides English, by code: the catalogs it has. */
export type Speaks = (code: string) => boolean;

/** The same from a list of BCP 47 tags (an extension manifest's `languages`). */
export const speaksTags = (tags: readonly string[] = []): Speaks => (code) => tags.includes(localeInfo(code).bcp47);

/** A language, else the one it falls back to (`de_DE` → `de`), else English: the first the app speaks. */
function nearest(code: string, speaks: Speaks): string {
  for (let c: string | undefined = code; c && c !== SOURCE_LOCALE; c = localeInfo(c).fallback) if (speaks(c)) return c;
  return SOURCE_LOCALE;
}

/** The language to show. `chosen`: the person's own (the OwnWing `locale` claim, a BCP 47 tag): that one, or
 * English when the app doesn't speak it, never a third. None chosen (Automatic): the first of
 * `asked` (the browser's or the phone's languages) the app speaks, else English. */
export function negotiate(chosen: string | null | undefined, asked: readonly string[] = [], speaks: Speaks = () => true): string {
  const own = matchLocale(chosen);
  if (own) return nearest(own, speaks);
  for (const tag of asked) {
    const code = matchLocale(tag);
    if (!code) continue;
    const near = nearest(code, speaks);
    if (near !== SOURCE_LOCALE || code.startsWith("en")) return near;
  }
  return SOURCE_LOCALE;
}

/** The language the person chose and this app doesn't speak (it shows English and says so), or null.
 * Automatic is no choice, and a kind of English is served by English. */
export function unspoken(chosen: string | null | undefined, speaks: Speaks): LocaleInfo | null {
  const own = matchLocale(chosen);
  return own && !own.startsWith("en") && nearest(own, speaks) === SOURCE_LOCALE ? localeInfo(own) : null;
}

/** A language's name in another: `languageName("fr", "en")` is "French". */
export function languageName(tag: string, inLang: string): string {
  return new Intl.DisplayNames([inLang], { type: "language" }).of(tag) ?? localeInfo(matchLocale(tag)).name;
}

export type Translator = {
  /** the language's code (`zh_CN`), BCP 47 tag (`zh-Hans-CN`, for `<html lang>` and Intl) and direction */
  readonly locale: string;
  readonly lang: string;
  readonly dir: Dir;
  /** The message for `id` in this language, else the English given here; ICU placeholders filled from `vars`. */
  t(id: string, english: string, vars?: Vars): string;
  number(n: number, opts?: Intl.NumberFormatOptions): string;
  date(d: Date | number, opts?: Intl.DateTimeFormatOptions): string;
  list(items: readonly string[], opts?: Intl.ListFormatOptions): string;
  relative(value: number, unit: Intl.RelativeTimeFormatUnit, opts?: Intl.RelativeTimeFormatOptions): string;
};

/** A translator for one language and its catalog (null or {} for English). */
export function translator(locale: string, catalog?: Catalog | null): Translator {
  const info = localeInfo(locale);
  const lang = info.bcp47;
  const isolate = info.dir === "rtl";
  return {
    locale: info.code,
    lang,
    dir: info.dir,
    t(id, english, vars) {
      const own = catalog?.[id];
      if (own !== undefined) {
        try {
          return formatMessage(own, vars, lang, isolate);
        } catch {
          /* a broken translation never breaks the page: English below */
        }
      }
      try {
        return formatMessage(english, vars, lang, isolate);
      } catch {
        return english;
      }
    },
    number: (n, opts) => new Intl.NumberFormat(lang, opts).format(n),
    date: (d, opts) => new Intl.DateTimeFormat(lang, opts).format(d),
    list: (items, opts) => new Intl.ListFormat(lang, opts).format(items),
    relative: (value, unit, opts) => new Intl.RelativeTimeFormat(lang, { numeric: "auto", ...opts }).format(value, unit),
  };
}

// ───── ICU MessageFormat: {name}, {n, number[, integer|percent]}, {d, date|time[, short|medium|long|full]},
// {n, plural|selectordinal, [offset:k] =0 {…} one {# …} other {…}}, {x, select, a {…} other {…}}.
// Apostrophes as ICU: '' is one ', and '{ … }' is literal text; any other ' is just an apostrophe.

type Node =
  | string
  | { k: "arg"; name: string; type?: "number" | "date" | "time"; style?: string }
  | { k: "plural"; name: string; ordinal: boolean; offset: number; opts: Record<string, Node[]> }
  | { k: "select"; name: string; opts: Record<string, Node[]> }
  | { k: "hash" };

export class MessageError extends Error {}

const parsed = new Map<string, Node[]>();

/** Formats one ICU message. Throws MessageError when the message itself is malformed. */
export function formatMessage(message: string, vars: Vars = {}, lang = "en", isolate = false): string {
  let nodes = parsed.get(message);
  if (!nodes) {
    nodes = parseMessage(message);
    parsed.set(message, nodes);
  }
  return render(nodes, vars, lang, isolate, null);
}

/** The placeholders a message uses (`#` excluded), for checks and tests. */
export function messageArgs(message: string): string[] {
  const out = new Set<string>();
  const walk = (ns: Node[]) => {
    for (const n of ns) {
      if (typeof n === "string" || n.k === "hash") continue;
      out.add(n.name);
      if (n.k === "plural" || n.k === "select") Object.values(n.opts).forEach(walk);
    }
  };
  walk(parseMessage(message));
  return [...out].sort();
}

export function parseMessage(src: string): Node[] {
  let i = 0;
  const fail = (why: string): never => {
    throw new MessageError(`${why} at ${i} in ${JSON.stringify(src)}`);
  };
  const ws = () => {
    while (i < src.length && /\s/.test(src.charAt(i))) i++;
  };
  const word = () => {
    const m = /^[\p{L}\p{N}_-]+/u.exec(src.slice(i));
    if (!m) fail("a name expected");
    i += m![0].length;
    return m![0];
  };
  const expect = (c: string) => {
    if (src[i] !== c) fail(`"${c}" expected`);
    i++;
  };

  function message(inPlural: boolean, nested: boolean): Node[] {
    const out: Node[] = [];
    let text = "";
    const flush = () => {
      if (text) out.push(text);
      text = "";
    };
    while (i < src.length) {
      const c = src[i];
      if (c === "'") {
        const n = src[i + 1];
        if (n === "'") {
          text += "'";
          i += 2;
        } else if (n === "{" || n === "}" || n === "|" || (inPlural && n === "#")) {
          i++;
          for (;;) {
            if (i >= src.length) fail("unclosed quote");
            if (src[i] === "'") {
              if (src[i + 1] === "'") {
                text += "'";
                i += 2;
                continue;
              }
              i++;
              break;
            }
            text += src[i++];
          }
        } else {
          text += "'";
          i++;
        }
      } else if (c === "{") {
        flush();
        i++;
        out.push(argument(inPlural));
      } else if (c === "}") {
        if (!nested) fail("unmatched }");
        break;
      } else if (c === "#" && inPlural) {
        flush();
        out.push({ k: "hash" });
        i++;
      } else {
        text += c;
        i++;
      }
    }
    flush();
    return out;
  }

  function argument(inPlural: boolean): Node {
    ws();
    const name = word();
    ws();
    if (src[i] === "}") {
      i++;
      return { k: "arg", name };
    }
    expect(",");
    ws();
    const type = word();
    ws();
    if (type === "number" || type === "date" || type === "time") {
      let style: string | undefined;
      if (src[i] === ",") {
        i++;
        const end = src.indexOf("}", i);
        if (end < 0) fail("} expected");
        style = src.slice(i, end).trim();
        i = end;
      }
      expect("}");
      return { k: "arg", name, type, style };
    }
    if (type !== "plural" && type !== "selectordinal" && type !== "select") return fail(`unknown type "${type}"`);
    expect(",");
    ws();
    let offset = 0;
    if (type !== "select" && src.startsWith("offset:", i)) {
      i += 7;
      ws();
      offset = Number(word());
      ws();
    }
    const opts: Record<string, Node[]> = {};
    while (i < src.length && src[i] !== "}") {
      let key: string;
      if (src[i] === "=") {
        i++;
        key = "=" + word();
      } else key = word();
      ws();
      expect("{");
      if (key in opts) fail(`"${key}" twice`);
      opts[key] = message(inPlural || type !== "select", true);
      expect("}");
      ws();
    }
    expect("}");
    if (!("other" in opts)) fail(`${type} without "other"`);
    return type === "select" ? { k: "select", name, opts } : { k: "plural", name, ordinal: type === "selectordinal", offset, opts };
  }

  const out = message(false, false);
  if (i < src.length) fail("unmatched }");
  return out;
}

const DATE_STYLES = new Set(["short", "medium", "long", "full"]);

function render(nodes: Node[], vars: Vars, lang: string, isolate: boolean, hash: number | null): string {
  let out = "";
  for (const n of nodes) {
    if (typeof n === "string") out += n;
    else if (n.k === "hash") out += hash === null ? "#" : new Intl.NumberFormat(lang).format(hash);
    else if (n.k === "arg") {
      const v = vars[n.name];
      if (v === undefined || v === null) out += `{${n.name}}`;
      else if (n.type === "number") {
        const o: Intl.NumberFormatOptions = n.style === "percent" ? { style: "percent" } : n.style === "integer" ? { maximumFractionDigits: 0 } : {};
        out += new Intl.NumberFormat(lang, o).format(Number(v));
      } else if (n.type === "date" || n.type === "time") {
        const style = (DATE_STYLES.has(n.style ?? "") ? n.style : "medium") as "short";
        out += new Intl.DateTimeFormat(lang, n.type === "date" ? { dateStyle: style } : { timeStyle: style }).format(v as Date | number);
      } else if (typeof v === "number") out += new Intl.NumberFormat(lang).format(v);
      else out += isolate ? `⁨${String(v)}⁩` : String(v);
    } else if (n.k === "select") {
      out += render(n.opts[String(vars[n.name])] ?? n.opts.other ?? [], vars, lang, isolate, hash);
    } else {
      const v = Number(vars[n.name]);
      const exact = n.opts[`=${v}`];
      const k = v - n.offset;
      const branch = exact ?? n.opts[new Intl.PluralRules(lang, { type: n.ordinal ? "ordinal" : "cardinal" }).select(k)] ?? n.opts.other ?? [];
      out += render(branch, vars, lang, isolate, k);
    }
  }
  return out;
}
