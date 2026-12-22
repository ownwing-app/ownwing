#!/usr/bin/env python3
"""OwnWing's translation pipeline: no network, no keys, made so a model reads and writes as few
tokens as possible. The ownwing-i18n skill is the guide; tools/i18n/ holds the shared data.

    tools/scripts/i18n/i18n extract [--check]            t("id", "English") calls in the code -> each app's en.json
    tools/scripts/i18n/i18n todo <locale> [--app X] [--limit N]
                                                   ONLY what <locale> lacks: TSV `id<TAB>English`, each
                                                   English string once for every app, + its glossary lines
    tools/scripts/i18n/i18n apply <locale> [--app X] < file.tsv
                                                   `id<TAB>translation` lines -> the translation memory
                                                   (--app: only the memory that app reads), validated;
                                                   then every app's catalogs are rebuilt
    tools/scripts/i18n/i18n derive [<locale>]            regional variants from their parent, zero tokens
    tools/scripts/i18n/i18n status [--app X]             coverage per language and app
    tools/scripts/i18n/i18n build [--check]              the catalogs apps load, the runtime copies, the locale tables
    tools/scripts/i18n/i18n check                        everything above is consistent (the `i18n` checks area)
    tools/scripts/i18n/i18n prune                        drops translations no app uses any more, and moves
                                                   each one into the memory of the app that uses it
    tools/scripts/i18n/i18n drop <locale>...             removes languages from the core and Pomodoro: their
                                                   memory, then their catalogs (git history keeps them)

English is the only language a change has to write (decision 0024). A language is added when someone
asks for it, for one app or for all; an app *speaks* it once SPEAKS of its strings are translated,
and only then does `build` write its catalog: a catalog that exists is a language the app speaks.
A missing translation is never a problem for `check`.

Model:
- The apps: the core's in `tools/i18n/apps.json`, each extension's in its own
  `extensions/<folder>/.agents/i18n.json` (paths from that folder; its extra kept terms in
  `.agents/glossary.tsv`, its manifest's name kept as written without one).
- The English lives in the code, `t("pomodoro.tasks.empty", "No tasks yet.")`; `extract` copies it into
  `<catalog>/en.json` (ids sorted, translator notes as "@id").
- An id's *hash* is 8 base32 characters of SHA-256 over its English (and note). The translation
  memory maps hash -> translation, so one English string is translated once for every app, and an
  edited English string (a new hash) is simply untranslated again (stale). The core's memory is
  `tools/i18n/tm/<code>.tsv`; an extension keeps its own, `extensions/<folder>/.agents/tm/<code>.tsv`, so
  the core's names none of its strings and the extension carries its translations wherever it goes.
  A string any core app uses lives in the core's, and every extension keeps its own copy of each
  translation its apps use (so it carries all it needs wherever it goes). An extension's own wording
  wins for its own apps: the same English can mean something else there ("Up" a running service,
  not a key), and a core translation must never rewrite it.
- `build` writes `<catalog>/<code>.json` (id -> translation, the language's fallbacks resolved) for
  every language that has any; apps load those. "=" in the memory means "the same as the fallback".
"""
from __future__ import annotations

import argparse, base64, functools, hashlib, json, os, re, sys, unicodedata
from collections import ChainMap
from dataclasses import dataclass, field

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
I18N = os.path.join(REPO, "tools", "i18n")
CANON_RUNTIME = "packages/sdk/typescript/src/i18n.ts"
CANON_NOTICE = "packages/sdk/react/src/i18n/LanguageNotice"  # .tsx and .css: "Files isn't in French yet"
CANON_RUNTIME_RS = "packages/sdk/rust/src/i18n.rs"
# files that carry a copy of the locale list, between "// <locales>" and "// </locales>" ("#" in YAML)
EMBEDS = [
    (CANON_RUNTIME, "ts"),
    ("apps/auth/server/src/users.rs", "rust"),
    ("packages/sdk/rust/src/i18n.rs", "rust-table"),
    ("clients/ios/Packages/OwnWingCore/Sources/OwnWingCore/I18n.swift", "swift-table"),
    ("clients/android/app/src/main/java/app/ownwing/core/LanguageRules.kt", "kotlin-table"),
    ("clients/ios/project.yml", "yaml-tags"),
]
# what each core app speaks, for OwnWing's language list (written by build; the image has only apps/auth/server)
SPEAKS_TABLE = "apps/auth/server/src/languages.json"
# the share of an app's strings a language needs before the app speaks it (decision 0024); below it the
# app stays in English, whole, and says so
SPEAKS = 0.80
# the extension that ships with the core, so `drop` may touch its memory; any other extension's is its own
CORE_EXTENSION = "pomodoro"
CODE_EXT = (".ts", ".tsx", ".js", ".jsx", ".mjs", ".rs", ".swift", ".kt")
ID_RE = re.compile(r"^[a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+$")
B32 = re.compile(r"^[a-z2-7]{8}$")


def die(msg: str, code: int = 2):
    print(msg, file=sys.stderr)
    sys.exit(code)


# ───── shared data ─────────────────────────────────────────────────────────────────────────────


def load_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def rel(p):
    return os.path.relpath(p, REPO)


class Data:
    def __init__(self):
        doc = load_json(os.path.join(I18N, "locales.json"))
        self.source = doc["source"]
        self.locales = {l["code"]: l for l in doc["locales"]}
        self.order = [l["code"] for l in doc["locales"]]
        self.apps = load_apps(REPO)
        self.glossary = load_glossaries(REPO, self.locales)

    def loc(self, code):
        if code not in self.locales:
            near = [c for c in self.order if c.lower().startswith(code.lower()[:2])]
            die(f"unknown locale {code!r}" + (f" (did you mean {', '.join(near)}?)" if near else "") + "; the list is tools/i18n/locales.json")
        return self.locales[code]

    def chain(self, code):
        """code, its fallbacks, never the source: zh_HK -> [zh_HK, zh_TW]."""
        out = []
        while code and code != self.source and code not in out:
            out.append(code)
            code = self.locales[code].get("fallback")
        return out

    def children(self, code):
        return [c for c in self.order if self.locales[c].get("fallback") == code and self.locales[c].get("derive")]


def extensions(root):
    """[(folder, its manifest or {})] for every extensions/<folder>/, in name order."""
    base = os.path.join(root, "extensions")
    out = []
    for name in sorted(os.listdir(base)) if os.path.isdir(base) else []:
        folder = os.path.join(base, name)
        if os.path.isdir(folder):
            manifest = os.path.join(folder, "ownwing-extension.json")
            out.append((folder, load_json(manifest) if os.path.isfile(manifest) else {}))
    return out


def load_apps(root):
    """The core apps (tools/i18n/apps.json, paths from the repo), then each extension's own
    (extensions/<folder>/.agents/i18n.json, paths from the extension's folder), every path made
    repo-relative. An app id is unique across all of them."""
    apps, where = [], {}

    def add(app, src):
        if app["id"] in where:
            first = next(a for a in apps if a["id"] == app["id"])
            if (first["catalog"], first["code"], first.get("runtime")) == (app["catalog"], app["code"], app.get("runtime")):
                return  # the same catalog listed twice (while it moves into its extension): once is enough
            die(f"{src}: app id {app['id']!r} is already {where[app['id']]}'s: an app id is unique across "
                "tools/i18n/apps.json and every extensions/*/.agents/i18n.json")
        where[app["id"]] = src
        apps.append(app)

    for app in load_json(os.path.join(root, "tools", "i18n", "apps.json"))["apps"]:
        add(app, "tools/i18n/apps.json")
    for folder, _ in extensions(root):
        path = os.path.join(folder, ".agents", "i18n.json")
        if not os.path.isfile(path):
            continue
        src = os.path.relpath(path, root)
        try:
            doc = load_json(path)
        except ValueError as e:
            die(f"{src}: not JSON ({e})")
        if not isinstance(doc, dict) or not isinstance(doc.get("apps"), list):
            die(f'{src}: {{"apps": [{{"id", "name", "catalog", "code": [...], "runtime"?, "notice"?}}]}} expected')

        def inside(p):
            if not isinstance(p, str) or not p or os.path.isabs(p):
                die(f"{src}: {p!r}: a path relative to the extension's folder expected")
            full = os.path.normpath(os.path.join(folder, p))
            if os.path.relpath(full, folder).split(os.sep)[0] == "..":
                die(f"{src}: {p!r} is outside {os.path.relpath(folder, root)}: an extension's catalogs and code are its own")
            return os.path.relpath(full, root)

        for app in doc["apps"]:
            if not isinstance(app, dict) or not all(k in app for k in ("id", "catalog", "code")) or not isinstance(app["code"], list):
                die(f"{src}: each app needs an id, a catalog and code (a list of folders)")
            app = dict(app, catalog=inside(app["catalog"]), code=[inside(c) for c in app["code"]], home=folder)
            for copy in ("runtime", "notice"):
                if app.get(copy):
                    app[copy] = inside(app[copy])
            add(app, src)
    return apps


@dataclass
class Glossary:
    keep: list = field(default_factory=list)  # terms kept verbatim everywhere
    fixed: dict = field(default_factory=dict)  # locale -> {term: translation}
    style: dict = field(default_factory=dict)  # locale -> how to address the reader


def load_glossaries(root, locales):
    """tools/i18n/glossary.tsv, then each extension's .agents/glossary.tsv; every extension's manifest
    `name` is kept as written too, so the core glossary names no extension."""
    g = load_glossary(os.path.join(root, "tools", "i18n", "glossary.tsv"), locales, root=root)
    for folder, manifest in extensions(root):
        path = os.path.join(folder, ".agents", "glossary.tsv")
        if os.path.isfile(path):
            load_glossary(path, locales, g, root, core=False)
        if isinstance(manifest.get("name"), str) and manifest["name"].strip():
            g.keep.append(manifest["name"])
    g.keep = sorted(dict.fromkeys(g.keep), key=len, reverse=True)
    return g


def load_glossary(path, locales, g=None, root=REPO, core=True):
    g = g or Glossary()
    name = os.path.relpath(path, root)
    for n, line in enumerate(open(path, encoding="utf-8"), 1):
        line = line.rstrip("\n")
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 3:
            die(f"{name}:{n}: three tab-separated columns expected (term, locale, translation)")
        term, loc, tr = parts
        if loc == "*":
            if tr:
                die(f"{name}:{n}: a '*' term is kept as written: leave its translation empty")
            g.keep.append(term)
        elif loc not in locales:
            die(f"{name}:{n}: unknown locale {loc!r}")
        elif term == "@style":
            if not core:
                die(f"{name}:{n}: how to address the reader (@style) is OwnWing's, in tools/i18n/glossary.tsv")
            g.style[loc] = tr
        else:
            if not core and g.fixed.get(loc, {}).get(term, tr) != tr:
                die(f"{name}:{n}: {term!r} is already {g.fixed[loc][term]!r} in {loc} (tools/i18n/glossary.tsv)")
            g.fixed.setdefault(loc, {})[term] = tr
    g.keep.sort(key=len, reverse=True)
    return g


def word_in(term, text, case=True):
    return re.search(r"(?<![\w])" + re.escape(term) + r"(?![\w])", text, 0 if case else re.I) is not None


def only_sentence_start(term, text):
    """"Photos and videos", "Files in the trash…": a kept name that only opens a sentence may be the plain word."""
    starts = [m.start() for m in re.finditer(r"(?<![\w])" + re.escape(term) + r"(?![\w])", text)]
    plain = term.isalpha() and term[1:].islower()  # Photos, Files, Pomodoro; never OwnWing, iPhone, OwnWing
    return plain and all(i == 0 or re.search(r"[.!?:]\s+$", text[:i]) for i in starts)


def hash_of(source: str, note: str | None) -> str:
    raw = (note + "\x04" + source) if note else source
    return base64.b32encode(hashlib.sha256(raw.encode("utf-8")).digest()).decode("ascii")[:8].lower()


# ───── ICU MessageFormat (mirrors parseMessage in packages/sdk/typescript/src/i18n.ts) ─────────────────


class ICUError(ValueError):
    pass


@functools.lru_cache(maxsize=None)
def parse_icu(src: str):
    """A list of nodes: str | ("arg", name, type) | ("plural", name, ordinal, {key: nodes}) |
    ("select", name, {key: nodes}) | ("hash",)."""
    i = 0

    def fail(why):
        raise ICUError(f"{why} at character {i}")

    def ws():
        nonlocal i
        while i < len(src) and src[i].isspace():
            i += 1

    def word():
        nonlocal i
        m = re.match(r"[\w-]+", src[i:])
        if not m:
            fail("a name expected")
        i += len(m.group(0))
        return m.group(0)

    def expect(c):
        nonlocal i
        if i >= len(src) or src[i] != c:
            fail(f'"{c}" expected')
        i += 1

    def message(in_plural, nested):
        nonlocal i
        out, text = [], []

        def flush():
            if text:
                out.append("".join(text))
                text.clear()

        while i < len(src):
            c = src[i]
            if c == "'":
                n = src[i + 1] if i + 1 < len(src) else ""
                if n == "'":
                    text.append("'")
                    i += 2
                elif n in "{}|" and n or (in_plural and n == "#"):
                    i += 1
                    while True:
                        if i >= len(src):
                            fail("unclosed quote")
                        if src[i] == "'":
                            if i + 1 < len(src) and src[i + 1] == "'":
                                text.append("'")
                                i += 2
                                continue
                            i += 1
                            break
                        text.append(src[i])
                        i += 1
                else:
                    text.append("'")
                    i += 1
            elif c == "{":
                flush()
                i += 1
                out.append(argument(in_plural))
            elif c == "}":
                if not nested:
                    fail("unmatched }")
                break
            elif c == "#" and in_plural:
                flush()
                out.append(("hash",))
                i += 1
            else:
                text.append(c)
                i += 1
        flush()
        return out

    def argument(in_plural):
        nonlocal i
        ws()
        name = word()
        ws()
        if i < len(src) and src[i] == "}":
            i += 1
            return ("arg", name, None)
        expect(",")
        ws()
        typ = word()
        ws()
        if typ in ("number", "date", "time"):
            if i < len(src) and src[i] == ",":
                end = src.find("}", i)
                if end < 0:
                    fail("} expected")
                i = end
            expect("}")
            return ("arg", name, typ)
        if typ not in ("plural", "selectordinal", "select"):
            fail(f'unknown type "{typ}"')
        expect(",")
        ws()
        if typ != "select" and src.startswith("offset:", i):
            i += 7
            ws()
            word()
            ws()
        opts = {}
        while i < len(src) and src[i] != "}":
            if src[i] == "=":
                i += 1
                key = "=" + word()
            else:
                key = word()
            ws()
            expect("{")
            if key in opts:
                fail(f'"{key}" twice')
            opts[key] = message(in_plural or typ != "select", True)
            expect("}")
            ws()
        expect("}")
        if "other" not in opts:
            fail(f'{typ} without "other"')
        if typ == "select":
            return ("select", name, opts)
        return ("plural", name, typ == "selectordinal", opts)

    out = message(False, False)
    if i < len(src):
        fail("unmatched }")
    return out


def icu_facts(nodes, facts=None):
    """args: {name}, plurals: [(name, ordinal, keys)], selects: {name: keys}."""
    if facts is None:
        facts = {"args": set(), "plurals": [], "selects": {}}
    for n in nodes:
        if isinstance(n, str) or n[0] == "hash":
            continue
        facts["args"].add(n[1])
        if n[0] == "plural":
            facts["plurals"].append((n[1], n[2], set(n[3])))
            for sub in n[3].values():
                icu_facts(sub, facts)
        elif n[0] == "select":
            facts["selects"].setdefault(n[1], set()).update(n[2])
            for sub in n[2].values():
                icu_facts(sub, facts)
    return facts


def icu_text(nodes):
    """The words a reader sees, placeholders left out (for script checks)."""
    out = []
    for n in nodes:
        if isinstance(n, str):
            out.append(n)
        elif n[0] in ("plural", "select"):
            for sub in n[-1].values():
                out.append(icu_text(sub))
    return " ".join(out)


# ───── validation of one translation ──────────────────────────────────────────────────────────

SCRIPTS = {
    "arabic": r"[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF\uFB50-\uFDFF\uFE70-\uFEFF]",
    "cjk": r"[\u3040-\u30FF\u3400-\u9FFF\uF900-\uFAFF]",
    "hangul": r"[\uAC00-\uD7AF\u1100-\u11FF]",
    "cyrillic": r"[\u0400-\u04FF]",
    "greek": r"[\u0370-\u03FF]",
    "thai": r"[\u0E00-\u0E7F]",
    "lao": r"[\u0E80-\u0EFF]",
    "georgian": r"[\u10A0-\u10FF]",
}
SCRIPT_OF = {"ar": "arabic", "fa": "arabic", "ug": "arabic", "zh_CN": "cjk", "zh_TW": "cjk", "zh_HK": "cjk", "ja": "cjk", "ko": "hangul",
             "ru": "cyrillic", "uk": "cyrillic", "be": "cyrillic", "bg": "cyrillic", "mk": "cyrillic", "sr": "cyrillic", "mn": "cyrillic",
             "el": "greek", "th": "thai", "lo": "lao", "ka": "georgian"}
EMBEDDINGS = re.compile("[\u202A-\u202E]")  # LRE RLE PDF LRO RLO: use isolates instead
RTL_MARKS = re.compile("[\u200F\u061C\u2067]")  # RLM ALM RLI: never in a left-to-right language


@functools.lru_cache(maxsize=None)
def validate(data: Data, code: str, source: str, translation: str) -> list[str]:
    loc = data.locales[code]
    errs = []
    if not translation.strip():
        return ["empty"]
    if translation != translation.strip() and source == source.strip():
        errs.append("spaces at the start or end")
    try:
        src_nodes = parse_icu(source)
    except ICUError as e:
        return [f"the English itself is not valid ICU ({e})"]
    try:
        nodes = parse_icu(translation)
    except ICUError as e:
        return [f"not valid ICU: {e}"]
    s, t = icu_facts(src_nodes), icu_facts(nodes)
    for a in sorted(s["args"] - t["args"]):
        errs.append(f"missing {{{a}}}")
    for a in sorted(t["args"] - s["args"]):
        errs.append(f"{{{a}}} is not in the English")
    for name, ordinal, keys in t["plurals"]:
        allowed = set(loc["ordinal" if ordinal else "plural"])
        need = {"other"} if ordinal else set(loc["pluralNeeds"]) | {"other"}
        words = {k for k in keys if not k.startswith("=")}
        bad, lacking = words - allowed, need - words
        if bad:
            errs.append(f"{{{name}}}: {code} has no plural form {', '.join(sorted(bad))} (it has: {' '.join(loc['ordinal' if ordinal else 'plural'])})")
        if lacking:
            errs.append(f"{{{name}}}: {code} needs the plural forms {' '.join(o for o in ['zero', 'one', 'two', 'few', 'many', 'other'] if o in need)}")
    src_plurals = {p[0] for p in s["plurals"]}
    for name in sorted(src_plurals - {p[0] for p in t["plurals"]}):
        errs.append(f"{{{name}}} is a plural in the English: keep {{{name}, plural, …}}")
    for name, keys in s["selects"].items():
        if t["selects"].get(name, set()) != keys:
            errs.append(f"{{{name}, select}} needs exactly the cases {' '.join(sorted(keys))}")
    # a language with more plural forms than English repeats the sentence once per form
    forms = lambda x: max(1, len(re.findall(r"(?:\bzero|\bone|\btwo|\bfew|\bmany|\bother|=\d+)\s*\{", x)))
    if len(translation) > 3 * len(source) * max(1, forms(translation) / forms(source)) + 40:
        errs.append(f"too long ({len(translation)} characters for {len(source)})")
    if ("\n" in translation) != ("\n" in source):
        errs.append("line breaks differ from the English")
    for term in data.glossary.keep:
        # a declined name keeps its stem: Czech "na iPhonu", Slovenian "v Photosih"
        kept_stem = len(term) >= 5 and " " not in term and term[:-1] in translation
        if word_in(term, source) and term not in translation and not kept_stem and not only_sentence_start(term, source):
            errs.append(f'keep "{term}" as written')
    if EMBEDDINGS.search(translation):
        errs.append("bidi embedding or override characters (U+202A–U+202E): use isolates (U+2066–U+2069) if any")
    opened = sum(translation.count(c) for c in "\u2066\u2067\u2068")
    if opened != translation.count("\u2069"):
        errs.append("unbalanced bidi isolates")
    if loc["dir"] == "ltr" and RTL_MARKS.search(translation):
        errs.append("right-to-left marks in a left-to-right language")
    script = SCRIPT_OF.get(code)
    if script:
        words = icu_text(src_nodes)
        for term in data.glossary.keep:
            words = words.replace(term, " ")
        # a short label kept exactly as written (CPU, Tailscale {state}, {fps} fps) is a name or a unit, not a miss
        kept = (translation.strip() == source.strip() and len(re.findall(r"[A-Za-z]{2,}", words)) <= 3
                and not re.search(r"\b[a-z]{4,}", words))
        # "{used} of {total}" → "{used} / {total}", an address, brand names or official acronyms
        # (ownwing.example.com, "GST/QST (TPS/TVQ)", "Bureau en Gros, Adobe…"): no word that needs the script,
        # so the same text is a translation too
        plain = re.sub(r"\S+@\S+|\b[\w-]+(\.[\w-]+)+\b|\b[A-Z]\w*-\w+\b", " ", words)  # addresses, Pi-hole-style names
        if not re.search(r"\b[a-z]{4,}", plain):
            kept = True
        if re.search(r"[A-Za-z]{2,}", words) and not kept and not re.search(SCRIPTS[script], translation):
            errs.append(f"not translated: no {script} letters")
        # a word half in Latin letters ("كاuser", "файлs") is a slip; scripts written with spaces only
        if script in ("arabic", "cyrillic", "greek", "georgian"):
            bare = re.sub(r"\{[^{}]*\}", " ", translation)
            for term in data.glossary.keep:
                bare = bare.replace(term, " ")
            bare = re.sub(r"[\u060C\u061B\u061F\u066A-\u066D]", " ", bare)  # Arabic comma, semicolon, question mark, %
            if script == "arabic":  # و ب ل ك ف attach to the next word, a Latin name too ("وGoogle")
                bare = re.sub(r"(?<![\u0600-\u06FF])[\u0648\u0628\u0644\u0643\u0641](?=[A-Za-z])", " ", bare)
            if re.search(SCRIPTS[script] + r"[A-Za-z]|[A-Za-z]" + SCRIPTS[script], bare):
                errs.append(f"a word mixes Latin and {script} letters")
    return errs


def fixed_term_warnings(data, code, source, translation):
    out = []
    for term, want in data.glossary.fixed.get(code, {}).items():
        if word_in(term, source, case=False) and want.lower() not in translation.lower():
            out.append(f'glossary: "{term}" is "{want}" in {code}')
    return out


# ───── extraction: t("id", "English" /* note */) in the code ─────────────────────────────────

LIT = r"""("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\$]|\\.|\$(?!\{))*`)"""
CALL = re.compile(r"""(?<![\w$])(?:tm?|styledT)\(\s*(["'`])([a-z][a-z0-9_.]*)\1\s*,\s*""" + LIT + r"""\s*(?:/\*\s*(.*?)\s*\*/\s*)?(?=[,)])""", re.S)
ANY_CALL = re.compile(r"""(?<![\w$])(?:tm?|styledT)\(\s*(["'`])([a-z][a-z0-9_]*\.[a-z0-9_.]*)\1""")
ESC = {"n": "\n", "t": "\t", "r": "\r", "\\": "\\", '"': '"', "'": "'", "`": "`", "0": "\0", "$": "$", "{": "{", "}": "}"}


def unescape(lit: str) -> str:
    body = lit[1:-1]
    out, i = [], 0
    while i < len(body):
        c = body[i]
        if c == "\\" and i + 1 < len(body):
            n = body[i + 1]
            if n == "u":
                if body[i + 2:i + 3] == "{":
                    end = body.index("}", i)
                    out.append(chr(int(body[i + 3:end], 16)))
                    i = end + 1
                else:
                    out.append(chr(int(body[i + 2:i + 6], 16)))
                    i += 6
                continue
            if n == "\n":
                i += 2
                continue
            out.append(ESC.get(n, n))
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def code_files(app):
    for root in app["code"]:
        base = os.path.join(REPO, root)
        for dirpath, dirs, files in os.walk(base):
            dirs[:] = [d for d in dirs if d not in ("node_modules", "dist", "target", ".build", "locales")]
            for f in sorted(files):
                if f.endswith(CODE_EXT) and not f.endswith(".d.ts"):
                    p = os.path.join(dirpath, f)
                    if os.path.abspath(p) == os.path.join(REPO, app.get("runtime", "-")):
                        continue
                    yield p


def in_comment(text, pos):
    """A doc comment's example (a line that starts with //, /* or *) is not a string of the app."""
    start = text.rfind("\n", 0, pos) + 1
    return text[start:pos].lstrip().startswith(("//", "/*", "*"))


def scan(app):
    """id -> (english, note, where); errors."""
    found, errs = {}, []
    for path in code_files(app):
        text = open(path, encoding="utf-8").read()
        ok_at = set()
        for m in CALL.finditer(text):
            if in_comment(text, m.start()):
                ok_at.add(m.start())
                continue
            line = text.count("\n", 0, m.start()) + 1
            where = f"{rel(path)}:{line}"
            ok_at.add(m.start())
            id_, english, note = m.group(2), unescape(m.group(3)), (m.group(4) or None)
            if not ID_RE.match(id_):
                errs.append(f"{where}: id {id_!r}: lowercase words joined by dots, at least two (area.what)")
                continue
            if id_ in found and found[id_][:2] != (english, note):
                errs.append(f"{where}: {id_} says {english!r} here but {found[id_][0]!r} at {found[id_][2]}: one id, one English text")
                continue
            try:
                parse_icu(english)
            except ICUError as e:
                errs.append(f"{where}: {id_}: the English is not valid ICU ({e})")
            found.setdefault(id_, (english, note, where))
        for m in ANY_CALL.finditer(text):
            if m.start() not in ok_at and not in_comment(text, m.start()):
                line = text.count("\n", 0, m.start()) + 1
                errs.append(f"{rel(path)}:{line}: t({m.group(2)!r}, …): the English must be one string literal right after the id")
    return found, errs


def catalog_dir(app):
    return os.path.join(REPO, app["catalog"])


def read_source(app):
    """[(id, english, note, hash)] from the app's en.json."""
    path = os.path.join(catalog_dir(app), "en.json")
    if not os.path.exists(path):
        return []
    doc = load_json(path)
    out = []
    for k, v in doc.items():
        if k.startswith("@"):
            continue
        note = doc.get("@" + k)
        out.append((k, v, note, hash_of(v, note)))
    return out


def en_json(found):
    doc = {}
    for id_ in sorted(found):
        english, note, _ = found[id_]
        doc[id_] = english
        if note:
            doc["@" + id_] = note
    return dumps(doc)


def dumps(doc):
    return json.dumps(doc, ensure_ascii=False, indent=2) + "\n"


# ───── the translation memory ─────────────────────────────────────────────────────────────────


def tm_path(code, home=None):
    """The core's memory for a language, or an extension's (home: its folder)."""
    return os.path.join(home, ".agents", "tm", f"{code}.tsv") if home else os.path.join(I18N, "tm", f"{code}.tsv")


def tm_homes(data):
    """Where memories live: the core (None), then every extension folder with apps of its own."""
    out = [None]
    for app in data.apps:
        if app.get("home") and app["home"] not in out:
            out.append(app["home"])
    return out


def homes_of(data, h, was):
    """Which memories a translation belongs in: the core's when a core app uses its string, and every
    extension's whose apps use it; one nobody uses stays where it was."""
    if not hasattr(data, "_homes"):
        owner = {app["id"]: app.get("home") for app in data.apps}
        data._homes = {}
        for hh, u in units(data).items():
            data._homes[hh] = list(dict.fromkeys(owner[a] for a, _ in u.uses))
    return data._homes.get(h, [was])


def own_view(data, tms, home):
    """The memories as an app in `home` reads them: its extension's own wording first, then the rest
    (the core's app reads them as they are)."""
    if not home:
        return tms
    own = getattr(data, "_own", {})
    return {c: ChainMap(own.get((c, home), {}), tm) for c, tm in tms.items()}


def tsv_escape(s):
    return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n")


def tsv_unescape(s):
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t", "\\": "\\"}.get(m.group(1), "\\" + m.group(1)), s)


def read_tm(data, code):
    """The core's memory for a language and every extension's, as one (the core's wording first);
    data._was remembers which file each line came from, data._own each extension's own lines."""
    out = {}
    was = getattr(data, "_was", None) or {}
    data._was = was
    own = getattr(data, "_own", None) or {}
    data._own = own
    for home in tm_homes(data):
        p = tm_path(code, home)
        if not os.path.exists(p):
            continue
        for n, line in enumerate(open(p, encoding="utf-8"), 1):
            line = line.rstrip("\n")
            if not line:
                continue
            h, _, tr = line.partition("\t")
            if not B32.match(h) or not tr:
                die(f"{rel(p)}:{n}: `hash<TAB>translation` expected")
            out.setdefault(h, tsv_unescape(tr))
            was.setdefault((code, h), home)
            if home:
                own.setdefault((code, home), {})[h] = tsv_unescape(tr)
    return out


def write_tm(data, code, tm, only=()):
    """Each translation into the memories it belongs in (homes_of), an extension's in its own wording
    when it has one; a memory left empty is removed. `only`: the memories (homes) that may start having
    this language; any other is written only when it has it already, so a language asked for in one
    app never seeps into the rest. Empty: every memory may."""
    was = getattr(data, "_was", {})
    own = getattr(data, "_own", {})
    parts = {home: {} for home in tm_homes(data)}
    for h, v in tm.items():
        for home in homes_of(data, h, was.get((code, h))):
            home = home if home in parts else None
            parts[home][h] = own.get((code, home), {}).get(h, v) if home else v
    for home, part in parts.items():
        p = tm_path(code, home)
        if only and home not in only and not os.path.exists(p):
            continue
        if not part:
            if os.path.exists(p):
                os.remove(p)
            continue
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w", encoding="utf-8") as f:
            for h in sorted(part):
                f.write(f"{h}\t{tsv_escape(part[h])}\n")


# ───── everything the apps say, once ──────────────────────────────────────────────────────────


@dataclass
class Unit:
    hash: str
    source: str
    note: str | None
    uses: list  # [(app id, string id)]


def units(data, only_app=None):
    """hash -> Unit, in app order then id order (todo batches are stable)."""
    out = {}
    for app in data.apps:
        if only_app and app["id"] != only_app:
            continue
        for id_, src, note, h in read_source(app):
            u = out.setdefault(h, Unit(h, src, note, []))
            u.uses.append((app["id"], id_))
    return out


def resolve(data, tms, code, h, source):
    """A string's text in `code`, its fallbacks resolved; None = English."""
    for c in data.chain(code):
        v = tms[c].get(h)
        if v is None:
            continue
        if v == "=":
            continue  # same as the next language in the chain
        return v
    return None


# ───── derive: regional variants from their parent ────────────────────────────────────────────

IZE = ["organ", "custom", "recogn", "author", "synchron", "optim", "minim", "maxim", "priorit", "personal", "summar",
       "final", "categor", "memor", "apolog", "visual", "normal", "util", "initial", "real", "special", "standard"]
UK = {"color": "colour", "colors": "colours", "colored": "coloured", "favorite": "favourite", "favorites": "favourites",
      "favorited": "favourited", "center": "centre", "centers": "centres", "centered": "centred", "canceled": "cancelled",
      "canceling": "cancelling", "gray": "grey", "behavior": "behaviour", "behaviors": "behaviours", "catalog": "catalogue",
      "catalogs": "catalogues", "labeled": "labelled", "labeling": "labelling", "modeling": "modelling", "traveled": "travelled",
      "dialog": "dialogue", "neighbor": "neighbour", "neighbors": "neighbours", "honor": "honour", "license": "licence",
      "licenses": "licences", "analyze": "analyse", "analyzed": "analysed", "analyzing": "analysing", "fulfill": "fulfil",
      "enroll": "enrol", "enrollment": "enrolment", "program": "programme"}
for stem in IZE:
    for us, uk in (("ize", "ise"), ("izes", "ises"), ("ized", "ised"), ("izing", "ising"), ("ization", "isation"), ("izations", "isations")):
        UK[stem + us] = stem + uk
UK.pop("program")  # a computer program is a program in British English too
UK.pop("license")  # the verb stays "license"; the noun differs: too ambiguous to change blindly
UK.pop("licenses")
INFORMAL_DE = re.compile(r"\b(du|dich|dir|dein|deine|deinen|deinem|deiner|deines|euch|euer|eure|euren|eurem|eurer)\b", re.I)
SPAIN_ES = re.compile(r"\b(vosotros|vosotras|os|vuestro|vuestra|vuestros|vuestras|ordenador|ordenadores|móvil|móviles|fichero|ficheros|coger|vale)\b|\b\w+(áis|éis)\b", re.I)


def uk_spelling(text):
    def one(m):
        w = m.group(0)
        uk = UK.get(w.lower())
        if not uk:
            return w
        if w.isupper():
            return uk.upper()
        if w[0].isupper():
            return uk[0].upper() + uk[1:]
        return uk
    return re.sub(r"[A-Za-z]+", one, text)


def derive_one(data, tms, code, u):
    """What derive puts in the memory for this unit: a text, "=" (same as the parent) or None."""
    rule, parent = data.locales[code]["derive"], data.locales[code]["fallback"]
    if rule == "spelling":
        uk = uk_spelling(u.source)
        if uk == u.source:
            return "="
        return uk if not validate(data, code, u.source, uk) else None
    p = resolve(data, tms, parent, u.hash, u.source)
    if p is None:
        return None
    if rule == "formal" and not INFORMAL_DE.search(p):
        return "="
    if rule == "latam" and not SPAIN_ES.search(p):
        return "="
    return None


def run_derive(data, tms, codes, all_units, quiet=False):
    changed = set()
    for code in codes:
        rule = data.locales[code].get("derive")
        if not rule:
            continue
        tm, n_new, n_dropped = tms[code], 0, 0
        for u in all_units.values():
            have = tm.get(u.hash)
            want = derive_one(data, tms, code, u)
            if have is None and want is not None:
                tm[u.hash] = want
                n_new += 1
            elif have == "=" and want != "=" and rule != "spelling":
                del tm[u.hash]  # the parent's new text no longer fits (an informal "du", Spain's "vosotros")
                n_dropped += 1
        if n_new or n_dropped:
            changed.add(code)
        if not quiet:
            print(f"derive {code} from {data.locales[code]['fallback']} ({rule}): {n_new} filled, {n_dropped} dropped", file=sys.stderr)
    return changed


# ───── which languages an app speaks ───────────────────────────────────────────────────────────


def app_group(app):
    """What a person sees as one app: its web and its server's pages (tools/i18n/apps.json `speaksFor`), or
    all the catalogs of an extension. They speak a language together or not at all."""
    if app.get("home"):
        return "ext:" + os.path.basename(app["home"])
    return " ".join(app.get("speaksFor") or [app["id"]])


def translated(data, view, code, h):
    """Is this string done in `code`, by itself or through its fallback (British English that is spelled
    like the English counts)?"""
    return any(view[c].get(h) is not None for c in data.chain(code))


def coverage(data, tms):
    """{group: {code: share of its strings translated}}, for the languages somebody asked for: the ones
    with a memory of their own."""
    groups = {}
    for app in data.apps:
        groups.setdefault(app_group(app), []).append(app)
    out = {}
    for g, apps in groups.items():
        strings = [(own_view(data, tms, a.get("home")), h) for a in apps for _, _, _, h in read_source(a)]
        out[g] = {code: sum(translated(data, view, code, h) for view, h in strings) / len(strings) for code in tms if tms[code]} if strings else {}
    return out


def speaks(data, tms):
    """{group: [codes it speaks]}, English aside, in tools/i18n/locales.json's order."""
    return {g: [c for c in data.order if share.get(c, 0) >= SPEAKS] for g, share in coverage(data, tms).items()}


def speaks_table(data, spoken):
    """apps/auth/server/src/languages.json: core app id -> the BCP 47 tags it speaks besides English."""
    rows = {}
    for app in data.apps:
        for launcher in app.get("speaksFor", []):
            rows[launcher] = [data.locales[c]["bcp47"] for c in spoken.get(app_group(app), [])]
    return "{\n" + ",\n".join(f"  {json.dumps(k)}: {json.dumps(v)}" for k, v in sorted(rows.items())) + "\n}\n"


def with_languages(text, tags, path):
    """An extension's manifest with its `languages` brought up to date, the rest as it was written."""
    line = '"languages": ' + json.dumps(tags)
    now = re.search(r'"languages"\s*:\s*\[[^\]]*\]', text)
    if now:
        return text if json.loads("{" + now.group(0) + "}")["languages"] == tags else text[:now.start()] + line + text[now.end():]
    if not tags:
        return text
    at = re.search(r'^([ \t]*)"version"\s*:\s*"[^"]*",[ \t]*\n', text, re.M)
    if not at:
        die(f'{path}: add "languages": {json.dumps(tags)} by hand (no "version" line to put it after)')
    return text[:at.end()] + at.group(1) + line + ",\n" + text[at.end():]


# ───── build: what the apps load ──────────────────────────────────────────────────────────────


def embed_block(kind, data, spoken):
    if kind == "ts":
        rows = []
        for c in data.order:
            l = data.locales[c]
            rows.append("  " + json.dumps([l["code"], l["bcp47"], l["name"], l["dir"], l.get("fallback", ""), " ".join(l.get("aliases", []))], ensure_ascii=False).replace('","', '", "') + ",")
        return "const TABLE: readonly (readonly [string, string, string, Dir, string, string])[] = [\n" + "\n".join(rows) + "\n];\n"
    if kind == "rust":
        tags = [data.locales[c]["bcp47"] for c in data.order]
        lines, cur = [], "   "
        for t in tags:
            piece = f' "{t}",'
            if len(cur) + len(piece) > 100:
                lines.append(cur)
                cur = "   "
            cur += piece
        lines.append(cur)
        return f"pub const LOCALES: [&str; {len(tags)}] = [\n" + "\n".join(lines) + "\n];\n"
    if kind == "rust-table":
        rows = []
        for c in data.order:
            l = data.locales[c]
            cells = [l["code"], l["bcp47"], l["name"], l["dir"], l.get("fallback", ""), " ".join(l.get("aliases", []))]
            rows.append("    (" + ", ".join(json.dumps(x, ensure_ascii=False) for x in cells) + "),")
        return f"const TABLE: [(&str, &str, &str, &str, &str, &str); {len(rows)}] = [\n" + "\n".join(rows) + "\n];\n"
    if kind == "swift-table":
        rows = []
        for c in data.order:
            l = data.locales[c]
            cells = [l["code"], l["bcp47"], l["name"], l["dir"], l.get("fallback", ""), " ".join(l.get("aliases", []))]
            rows.append("        (" + ", ".join(json.dumps(x, ensure_ascii=False) for x in cells) + "),")
        return "    private static let TABLE: [(String, String, String, String, String, String)] = [\n" + "\n".join(rows) + "\n    ]\n"
    if kind == "kotlin-table":
        rows = []
        for c in data.order:
            l = data.locales[c]
            cells = [l["code"], l["bcp47"], l["name"], l["dir"], l.get("fallback", ""), " ".join(l.get("aliases", []))]
            rows.append("        AppLanguage(" + ", ".join(json.dumps(x, ensure_ascii=False) for x in cells) + "),")
        return "    val all: List<AppLanguage> = listOf(\n" + "\n".join(rows) + "\n    )\n"
    if kind == "yaml-tags":  # CFBundleLocalizations in clients/ios/project.yml (the phone's per-app Language list)
        return "".join(f'          - "{data.locales[c]["bcp47"]}"\n' for c in [data.source, *spoken.get("ios", [])])
    raise ValueError(kind)


def with_embed(text, kind, data, path, spoken):
    m = re.search(r"((?://|#) <locales>[^\n]*\n)(.*?)([ \t]*(?://|#) </locales>)", text, re.S)
    if not m:
        die(f"{path}: no // <locales> … // </locales> block")
    return text[:m.start(2)] + embed_block(kind, data, spoken) + text[m.end(2):]


def notice_files(app):
    """An app's copy of the "isn't in French yet" notice: path -> content."""
    if not app.get("notice"):
        return {}
    base = os.path.splitext(app["notice"])[0]
    return {base + ext: open(os.path.join(REPO, CANON_NOTICE + ext), encoding="utf-8").read() for ext in (".tsx", ".css")}


def planned_files(data, tms):
    """path -> content of everything `build` owns."""
    out = {}
    spoken = speaks(data, tms)
    out[SPEAKS_TABLE] = speaks_table(data, spoken)
    canon = open(os.path.join(REPO, CANON_RUNTIME), encoding="utf-8").read()
    for path, kind in EMBEDS:
        text = canon if path == CANON_RUNTIME else open(os.path.join(REPO, path), encoding="utf-8").read()
        out[path] = with_embed(text, kind, data, path, spoken)
    runtime = out[CANON_RUNTIME]
    for app in data.apps:
        if app.get("runtime"):
            # a Rust app (a core app's server) keeps a copy of the Rust runtime, the rest of the TypeScript one
            out[app["runtime"]] = out[CANON_RUNTIME_RS] if app["runtime"].endswith(".rs") else runtime
        src = read_source(app)
        view = own_view(data, tms, app.get("home"))
        out.update(notice_files(app))
        for code in data.order:
            if code == data.source:
                continue
            if code not in spoken[app_group(app)]:
                out[os.path.join(app["catalog"], f"{code}.json")] = None
                continue
            doc = {}
            for id_, english, note, h in src:
                v = resolve(data, view, code, h, english)
                if v is not None and v != english and not validate(data, code, english, v):
                    doc[id_] = v
            path = os.path.join(app["catalog"], f"{code}.json")
            out[path] = dumps(dict(sorted(doc.items())))  # empty when it reads like the English: the app speaks it all the same
    for folder, manifest in extensions(REPO):
        g = "ext:" + os.path.basename(folder)
        if g in spoken and manifest:
            path = rel(os.path.join(folder, "ownwing-extension.json"))
            text = open(os.path.join(REPO, path), encoding="utf-8").read()
            out[path] = with_languages(text, [data.locales[c]["bcp47"] for c in spoken[g]], path)
    return out


def run_build(data, tms, check=False):
    stale = []
    for path, content in planned_files(data, tms).items():
        full = os.path.join(REPO, path)
        now = open(full, encoding="utf-8").read() if os.path.exists(full) else None
        if now == content:
            continue
        stale.append(path)
        if check:
            continue
        if content is None:
            os.remove(full)
        else:
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "w", encoding="utf-8") as f:
                f.write(content)
    return stale


def load_tms(data):
    return {c: read_tm(data, c) for c in data.order if c != data.source}


# ───── commands ───────────────────────────────────────────────────────────────────────────────


def cmd_extract(data, args):
    errs, stale = [], []
    for app in data.apps:
        if not args.check:  # its strings are the app's too: the copy first, then the reading
            for path, content in notice_files(app).items():
                with open(os.path.join(REPO, path), "w", encoding="utf-8") as f:
                    f.write(content)
        found, e = scan(app)
        errs += e
        path = os.path.join(catalog_dir(app), "en.json")
        want = en_json(found)
        now = open(path, encoding="utf-8").read() if os.path.exists(path) else None
        if now != want:
            stale.append(rel(path))
            if not args.check:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                open(path, "w", encoding="utf-8").write(want)
        print(f"{app['id']}: {len(found)} strings", file=sys.stderr)
    for e in errs:
        print(e, file=sys.stderr)
    if errs:
        return 1
    if args.check and stale:
        print("out of date (run tools/scripts/i18n/i18n extract): " + ", ".join(stale), file=sys.stderr)
        return 1
    if not args.check:
        run_build(data, load_tms(data))
    return 0


def batch_for(data, code, tms, app=None, limit=None):
    all_units = units(data, app)
    derivable = set()
    if data.locales[code].get("derive"):
        derivable = {h for h, u in all_units.items() if derive_one(data, tms, code, u) is not None}
    todo = [u for h, u in all_units.items() if h not in tms[code] and h not in derivable]
    return todo[:limit] if limit else todo


def cmd_todo(data, args):
    code = args.locale
    loc = data.loc(code)
    if code == data.source:
        die("en is the source: nothing to translate")
    tms = load_tms(data)
    batch = batch_for(data, code, tms, args.app, args.limit)
    if not batch:
        return 0
    text = " ".join(u.source for u in batch)
    lines = []
    if code in data.glossary.style:
        lines.append(f"# {code} ({loc['english']}), style: {data.glossary.style[code]}")
    keep = [t for t in data.glossary.keep if word_in(t, text)]
    if keep:
        lines.append("# keep as written: " + ", ".join(sorted(keep)))
    for term, tr in sorted(data.glossary.fixed.get(code, {}).items()):
        if word_in(term, text, case=False):
            lines.append(f"# {term} = {tr}")
    if any(icu_facts(parse_icu(u.source))["plurals"] for u in batch):
        lines.append("# plural forms: " + " ".join(sorted(set(loc["pluralNeeds"]) | {"other"}, key=["zero", "one", "two", "few", "many", "other"].index)))
    for u in batch:
        row = f"{u.hash}\t{tsv_escape(u.source)}"
        if u.note:
            row += f"\t{tsv_escape(u.note)}"
        lines.append(row)
    sys.stdout.write("\n".join(lines) + "\n")
    return 0


def cmd_apply(data, args):
    code = args.locale
    data.loc(code)
    if code == data.source:
        die("en is the source: change the English in the code, then run extract")
    tms = load_tms(data)
    all_units = units(data)
    only = {a.get("home") for a in data.apps if a["id"] == args.app} if args.app else ()
    ok, rejected, warnings = 0, [], []
    for n, raw in enumerate(sys.stdin, 1):
        line = raw.rstrip("\n").rstrip("\r")
        if not line.strip() or line.lstrip().startswith("#") or line.strip() in ("```", "```tsv"):
            continue
        parts = line.split("\t")
        loose = re.match(r"^([a-z2-7]{8}) +(\S.*)$", line)
        if len(parts) < 2 and loose:  # a model that wrote spaces for the tab: the id is 8 characters, so it's still clear
            parts = [loose.group(1), loose.group(2)]
        if len(parts) < 2:
            rejected.append((n, line.split()[0] if line.split() else "?", None, "no tab: `id<TAB>translation` expected"))
            continue
        h = parts[0].strip()
        u = all_units.get(h)
        if not u:
            rejected.append((n, h, None, "unknown id (not an English string any app has now)"))
            continue
        # a model that echoed the English column: id, English, translation
        tr = parts[2] if len(parts) == 3 and tsv_unescape(parts[1]) == u.source else "\t".join(parts[1:])
        tr = unicodedata.normalize("NFC", tsv_unescape(tr))
        errs = validate(data, code, u.source, tr)
        if errs:
            rejected.append((n, h, u, "; ".join(errs)))
            continue
        warnings += [f"line {n} ({h}): {w}" for w in fixed_term_warnings(data, code, u.source, tr)]
        tms[code][h] = tr
        ok += 1
    if ok:
        write_tm(data, code, tms[code], only)
        kids = [c for c in data.children(code) if tms[c]]  # a regional variant only where somebody asked for it
        for c in run_derive(data, tms, kids, all_units, quiet=True):
            write_tm(data, c, tms[c], only)
        run_build(data, tms)
    for w in warnings:
        print("warning: " + w, file=sys.stderr)
    for n, h, u, why in rejected:
        print(f"# rejected (line {n}) {h}: {why}")
        if u:
            print(f"{u.hash}\t{tsv_escape(u.source)}")
    print(f"{code}: {ok} applied, {len(rejected)} rejected" + (" (lines above: fix them and apply again)" if rejected else ""), file=sys.stderr)
    return 1 if rejected else 0


def cmd_derive(data, args):
    tms = load_tms(data)
    codes = [args.locale] if args.locale else [c for c in data.order if data.locales[c].get("derive") and tms[c]]
    for c in codes:
        if not data.loc(c).get("derive"):
            die(f"{c} has no derive rule in tools/i18n/locales.json")
    for c in run_derive(data, tms, codes, units(data)):
        write_tm(data, c, tms[c])
    run_build(data, tms)
    return 0


def cmd_status(data, args):
    """Per language somebody asked for: how much of each app is translated, `*` where the app speaks it."""
    tms = load_tms(data)
    apps = [a for a in data.apps if not args.app or a["id"] == args.app]
    srcs = {a["id"]: read_source(a) for a in apps}
    spoken, every = speaks(data, tms), units(data)
    print(f"{'locale':<7}  " + "  ".join(f"{a['id']:>{max(6, len(a['id']))}}" for a in apps))
    print(f"{'en':<7}  " + "  ".join(f"{len(srcs[a['id']]):>{max(6, len(a['id']))}}" for a in apps) + "  strings")
    for code in data.order:
        if code == data.source or not tms[code]:
            continue
        cells = []
        for a in apps:
            view, s = own_view(data, tms, a.get("home")), srcs[a["id"]]
            share = sum(translated(data, view, code, h) for _, _, _, h in s) / len(s) if s else 0
            cell = f"{int(100 * share)}%" + ("*" if code in spoken[app_group(a)] else " ")
            cells.append(f"{cell:>{max(6, len(a['id']))}}")
        orphans = sum(1 for h in tms[code] if h not in every)
        print(f"{code:<7}  " + "  ".join(cells) + (f"  {orphans} unused (prune)" if orphans and not args.app else ""))
    print(f"* the app speaks it ({int(100 * SPEAKS)}% of its strings or more); elsewhere it stays in English and says so")
    return 0


def cmd_build(data, args):
    stale = run_build(data, load_tms(data), check=args.check)
    if args.check and stale:
        print("out of date (run tools/scripts/i18n/i18n build): " + ", ".join(stale), file=sys.stderr)
        return 1
    for p in stale:
        print(f"wrote {p}", file=sys.stderr)
    return 0


def cmd_prune(data, args):
    live = units(data)
    for code, tm in load_tms(data).items():
        dead = [h for h in tm if h not in live]
        for h in dead:
            del tm[h]
        write_tm(data, code, tm, only=("nowhere new",))
        if dead:
            print(f"{code}: {len(dead)} unused translations dropped", file=sys.stderr)
    return 0


def cmd_drop(data, args):
    """The languages leave the core's memory and Pomodoro's; another extension's memory is its own."""
    for code in args.locales:
        if data.loc(code)["code"] == data.source:
            die("en is the source: it stays")
    homes = [h for h in tm_homes(data) if h is None or os.path.basename(h) == CORE_EXTENSION]
    for code in args.locales:
        had = [p for p in (tm_path(code, h) for h in homes) if os.path.exists(p)]
        for p in had:
            os.remove(p)
        print(f"{code}: " + (", ".join(rel(p) for p in had) + " removed" if had else "no memory to remove"), file=sys.stderr)
    run_build(data, load_tms(data))
    return 0


def cmd_check(data, args):
    problems = []
    # 1. the code and en.json agree; ids and English are well formed
    for app in data.apps:
        found, errs = scan(app)
        problems += errs
        path = os.path.join(catalog_dir(app), "en.json")
        if not os.path.exists(path) or open(path, encoding="utf-8").read() != en_json(found):
            problems.append(f"{rel(path)} doesn't match the code: run tools/scripts/i18n/i18n extract")
        # no orphan files: only <known code>.json in a catalog
        if os.path.isdir(catalog_dir(app)):
            for f in sorted(os.listdir(catalog_dir(app))):
                if f.endswith(".json") and f[:-5] not in data.locales:
                    problems.append(f"{rel(os.path.join(catalog_dir(app), f))}: not a language in tools/i18n/locales.json")
    # 2. one English text per hash (a collision would share a translation between two strings)
    seen = {}
    for app in data.apps:
        for id_, src, note, h in read_source(app):
            if h in seen and seen[h] != (src, note):
                problems.append(f"hash collision {h}: {src!r} and {seen[h][0]!r} (add a note to one)")
            seen[h] = (src, note)
    # 3. every translation in use is valid; every memory line is well formed
    tms = load_tms(data)
    live = units(data)
    for code, tm in tms.items():
        if tm and data.locales[code].get("derive") is None and any(v == "=" for v in tm.values()):
            problems.append(f"tools/i18n/tm/{code}.tsv: '=' only belongs to languages with a derive rule")
        for h, v in tm.items():
            u = live.get(h)
            if u and v != "=":
                for e in validate(data, code, u.source, v):
                    problems.append(f"tools/i18n/tm/{code}.tsv {h} ({u.source!r}): {e}")
    # 4. the locale data is whole
    for code, l in data.locales.items():
        for k in ("bcp47", "name", "dir", "plural", "pluralNeeds", "ordinal"):
            if k not in l:
                problems.append(f"tools/i18n/locales.json {code}: no {k} (run node tools/scripts/i18n/locales.mjs)")
        if l.get("fallback") and l["fallback"] not in data.locales:
            problems.append(f"tools/i18n/locales.json {code}: unknown fallback {l['fallback']}")
    # 5. the generated files are up to date (catalogs, runtime copies, locale tables)
    stale = run_build(data, tms, check=True)
    if stale:
        problems.append("out of date (run tools/scripts/i18n/i18n build): " + ", ".join(stale))
    for p in problems:
        print(p, file=sys.stderr)
    n = sum(len(read_source(a)) for a in data.apps)
    asked = [c for c in tms if tms[c]]
    print(f"i18n: {len(data.apps)} apps, {n} strings ({len(live)} unique), English and {len(asked)} other languages: " + ("FAILED" if problems else "ok"), file=sys.stderr)
    return 1 if problems else 0


def main(argv=None):
    p = argparse.ArgumentParser(prog="tools/scripts/i18n/i18n", description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("extract", help="t() calls in the code -> each app's en.json")
    s.add_argument("--check", action="store_true")
    s = sub.add_parser("todo", help="what a language lacks, as compact TSV")
    s.add_argument("locale")
    s.add_argument("--app")
    s.add_argument("--limit", type=int)
    s = sub.add_parser("apply", help="translations (TSV on stdin) into the memory, validated")
    s.add_argument("locale")
    s.add_argument("--app", help="only into the memory this app reads: a language for one app")
    s = sub.add_parser("derive", help="regional variants from their parent")
    s.add_argument("locale", nargs="?")
    s = sub.add_parser("status", help="coverage per language and app")
    s.add_argument("--app")
    s = sub.add_parser("build", help="the catalogs apps load, the runtime copies, the locale tables")
    s.add_argument("--check", action="store_true")
    sub.add_parser("check", help="everything is consistent")
    sub.add_parser("prune", help="drop translations no app uses")
    s = sub.add_parser("drop", help="remove languages from the core and Pomodoro")
    s.add_argument("locales", nargs="+")
    args = p.parse_args(argv)
    data = Data()
    if getattr(args, "app", None) and args.app not in [a["id"] for a in data.apps]:
        die(f"unknown app {args.app!r}: one of {', '.join(a['id'] for a in data.apps)} (tools/i18n/apps.json, extensions/*/.agents/i18n.json)")
    return globals()["cmd_" + args.cmd](data, args)


if __name__ == "__main__":
    sys.exit(main())
