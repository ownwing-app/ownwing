#!/usr/bin/env python3
"""A new OwnWing extension, generated: `./ownwing ext new <id> [--name N] [--color #RRGGBB] [--ios]`.

    ./ownwing ext new recipes --name "Recipes" --color "#13A898" --ios

Copies Pomodoro (extensions/pomodoro, the example and the template) into extensions/<id> with every name
changed: the id, the name, the env prefix, the i18n ids, the session cookie, the build paths, the
launcher's colour and order, the per-person folder. What is the timer's own stays (the `Pomodoro`
service class, src/pomodoro.ts, a person's pomodoro.json, "pomodoros" as a count, /api/timer, the tasks):
that is the data the new app replaces with its own. Then it writes a placeholder icon.svg and README.md, its
agent guide (AGENTS.md, CLAUDE.md) and its own agent material in extensions/<id>/.agents/ (ADR 0009):
parity.md (its web ↔ iPhone table), i18n.json (its catalogs, which `tools/scripts/i18n/i18n extract` finds
there; its name is kept as written in every language from its manifest) and a starter skill,
skills/<id>-dev/. It edits no core file for them: tools/scripts/agent/sync-agents.sh, run at the end, links
the skill into .claude/skills/ and lists the extension in tools/agent/extensions.md (both git-ignored).
The generated app is an *adaptive* extension: Pomodoro under a new name, which describes its screens as data
(src/screens.ts, built with the SDK's builders) and has no web UI code and no iPhone package: the web,
iPhone and Android apps draw its screens natively, and its server serves OwnWing's prebuilt web renderer
at its root. With --ios it also writes extensions/<id>/ios from tools/templates/extension-ios (a compiled Swift
module wired by clients/ios/scripts/extensions.sh), for what screens can't express; the compiled module then wins
on the phone.

What you still decide is the data (src/storage.ts, src/pomodoro.ts, src/timer.ts, the API routes in src/app.ts,
contract/), its screens (src/screens.ts, src/live.ts) and the icon. Checks need no edit: tools/scripts/agent/checks.sh discovers extensions/<folder>
(`tools/scripts/agent/checks.sh <id>`).

Nothing is left half-made: on any error every file it touched is put back. Written for Python 3.8+.
"""
from __future__ import annotations

import argparse, glob, json, os, re, shutil, subprocess, sys

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
TEMPLATE = os.path.join(REPO, "extensions", "pomodoro")
IOS_TEMPLATE = os.path.join(REPO, "tools", "templates", "extension-ios")
# OwnWing's own names (manifest_problems in ./ownwing, ext_add's reserved list), and names that would
# collide with the core's Swift packages (OwnWingCore, OwnWingUI) or folders under extensions/
RESERVED = {"photos", "files", "ownwing-ios", "ownwing-android", "ownwing-id", "home", "id", "caddy",
            "photos-ml", "www", "ios", "sdk", "schema", "pomodoro",
            "auth", "core", "ownwing", "templates"}
# the brand's colours kept free for new apps (.claude/skills/ownwing-icons/references/colours.md)
FREE_HUES = ["#A3D43B", "#D9A066", "#D986EA", "#FF9A3D", "#8FA9CC"]
INK = "#14183D"  # every logo's line, and the words on its colour
TEXT_EXT = (".ts", ".json", ".yaml", ".yml", ".md", ".svg", ".swift", ".tsx", ".js", ".mjs", ".cjs", ".sh")
TEXT_NAMES = ("Dockerfile", ".dockerignore")


def die(msg: str):
    print(f"ownwing: {msg}", file=sys.stderr)
    sys.exit(1)


def manifests():
    out = []
    for f in sorted(glob.glob(os.path.join(REPO, "extensions", "*", "ownwing-extension.json"))):
        try:
            out.append((os.path.dirname(f), json.load(open(f, encoding="utf-8"))))
        except (OSError, ValueError):
            pass
    return out


def hexrgb(c: str):
    return tuple(int(c[i:i + 2], 16) / 255 for i in (1, 3, 5))


def contrast(a: str, b: str) -> float:
    def lum(c):
        r, g, b = (v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in hexrgb(c))
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
    x, y = sorted((lum(a), lum(b)), reverse=True)
    return (x + 0.05) / (y + 0.05)


def bright(color: str) -> str:
    """The colour itself, or lighter until ink reads on it (4.5:1): it is the app's logo, its room and its paint."""
    out = color
    for step in range(1, 21):
        if contrast(out, INK) >= 4.5:
            break
        out = "#" + "".join(f"{round((v + (1 - v) * step / 20) * 255):02X}" for v in hexrgb(color))
    return out


# a placeholder logo: a page with a list (the drawing docs/brand/system/assets.mjs makes from MARK)
ICON = '''<svg viewBox="0 0 120 120" xmlns="http://www.w3.org/2000/svg"><rect x="2.300" y="2.300" width="115.400" height="115.400" rx="28" fill="{color}" stroke="#14183D" stroke-width="4.6"/><g transform="translate(60 60) rotate(0) scale(1 1)"><g transform="scale(1)"><path d="M-26 -36H26Q32 -36 32 -30V30Q32 36 26 36H-26Q-32 36 -32 30V-30Q-32 -36 -26 -36Z" fill="#fff" stroke="#14183D" stroke-width="4.6" stroke-linejoin="round" stroke-linecap="round"/><circle cx="-17" cy="-17" r="6" fill="#FFC83D" stroke="#14183D" stroke-width="4.6"/><path d="M-3 -17H18" fill="none" stroke="#14183D" stroke-width="4.6" stroke-linejoin="round" stroke-linecap="round"/><path d="M-19 2H18M-19 19H8" fill="none" stroke="#14183D" stroke-width="4.6" stroke-linejoin="round" stroke-linecap="round"/></g></g></svg>'''

MARK = '''// {name}'s logo: a placeholder (a page with a list) until it has its own; the ownwing-icons skill says how to
// draw one. Then `node docs/brand/system/assets.mjs {id}` writes icon.svg{and_swift}.
export default {{
  color: '{color}',
  symbol: F => F.p('M-26 -36H26Q32 -36 32 -30V30Q32 36 26 36H-26Q-32 36 -32 30V-30Q-32 -36 -26 -36Z', F.w, 4.6)
    + F.o(-17, -17, 6, F.y, 4.6) + F.l('M-3 -17H18', F.k, 4.6)
    + F.l('M-19 2H18M-19 19H8', F.k, 4.6),{swift}
}};
'''


# Pomodoro's `Pomodoro` as code (the service class) and as a word of the timer's (a finished round), not
# its name: kept, like every other part of the timer's data, until the new app replaces it
KEEP_POMODORO = re.compile(r"(?<=class )Pomodoro\b|(?<=new )Pomodoro\b|(?<=import \{ )Pomodoro\b|(?<=: )Pomodoro\b(?=[,)])"
                           r"|(?<=\.history\.done\", \")Pomodoro(?=\")")  # t("<key>.history.done", "Pomodoro")


def rename_pomodoro(text: str, n: dict) -> str:
    """Pomodoro's identity → the new extension's. What is the timer's own stays: lowercase `pomodoro` as code
    (src/pomodoro.ts, the `pomodoro` service object), the `Pomodoro` class, a person's `pomodoro.json`,
    "pomodoros" (a count), /api/timer and the tasks: that is the data the new app replaces."""
    id_, key, env, name = n["id"], n["key"], n["env"], n["name"]
    rules = [
        (r"extensions/pomodoro\b", f"extensions/{id_}"),
        (r"contract/pomodoro\.json", f"contract/{id_}.json"),
        (r'fixture\("pomodoro\.json"\)', f'fixture("{id_}.json")'),
        (r"`pomodoro\.json`", f"`{id_}.json`"),
        (r"`pomodoro`", f"`{id_}`"),
        # i18n ids: t("pomodoro.tab.timer", …), catalog["pomodoro.err.invalid"] (not the file pomodoro.json)
        (r"""(?<=["'`])pomodoro\.(?!json\b)(?=[a-z0-9_]+(?:\.[a-z0-9_]+)*["'`])""", f"{key}."),
        (r"\bpomodoro_(session|status)\b", lambda m: f"{key}_{m.group(1)}"),
        (r"\[pomodoro\]", f"[{id_}]"),
        (r"https://pomodoro\.", f"https://{id_}."),
        (r"ownwing://pomodoro/", f"ownwing://{id_}/"),
        (r"%2F%2Fpomodoro\.", f"%2F%2F{id_}."),
        (r'"pomodoro"', f'"{id_}"'),
        (r"client_id=pomodoro\b", f"client_id={id_}"),
        (r'"pomodoro-', f'"{id_}-'),
        (r"ownwing-pomodoro\b", f"ownwing-{id_}"),
        (r"^  pomodoro:$", f"  {id_}:"),
        (r"\bpomodoro\.\$\{OWNWING_DOMAIN", f"{id_}.${{OWNWING_DOMAIN"),
        (r"\bpomodoro:3000\b", f"{id_}:3000"),
        (r":-pomodoro\}", f":-{id_}}}"),
        (r"<project>-pomodoro\b", f"<project>-{id_}"),
        (r"POMODORO", env),
    ]
    for pat, rep in rules:
        text = re.sub(pat, rep if callable(rep) else (lambda _m, r=rep: r), text, flags=re.M)
    # the name last, but where `Pomodoro` is the timer's own (KEEP_POMODORO)
    kept = KEEP_POMODORO.sub("\0KEPT\0", text)
    return re.sub(r"\bPomodoro\b", lambda _m: name, kept).replace("\0KEPT\0", "Pomodoro")


def fill(text: str, n: dict) -> str:
    """tools/templates/extension-ios placeholders."""
    for k, v in (("__Type__", n["type"]), ("__camel__", n["camel"]), ("__id__", n["id"]), ("__key__", n["key"]),
                 ("__ENV__", n["env"]), ("__Name__", n["name"]), ("__Description__", n["description"]),
                 ("__Order__", str(n["order"])), ("__Accent__", n["color"][1:])):
        text = text.replace(k, v)
    left = re.findall(r"__[A-Za-z]+__", text)
    if left:
        raise RuntimeError(f"tools/templates/extension-ios: unknown placeholder {left[0]}")
    return text


def pretty(v, ind: int = 0) -> str:
    """JSON as Pomodoro's manifest is written: two spaces, short objects and lists on one line."""
    flat = json.dumps(v, ensure_ascii=False, separators=(", ", ": "))
    if ind and (not isinstance(v, (dict, list)) or len(flat) + ind <= 100):
        return flat.replace("{", "{ ", 1)[:-1] + " }" if isinstance(v, dict) and v else flat
    if isinstance(v, list):
        return "[\n" + ",\n".join(" " * (ind + 2) + pretty(x, ind + 2) for x in v) + "\n" + " " * ind + "]"
    return "{\n" + ",\n".join(" " * (ind + 2) + json.dumps(k) + ": " + pretty(x, ind + 2) for k, x in v.items()) + "\n" + " " * ind + "}"


def is_text(path: str) -> bool:
    return path.endswith(TEXT_EXT) or os.path.basename(path) in TEXT_NAMES


def readme(n: dict) -> str:
    ios = (f"\n| The compiled iPhone module (`{n['type']}Module`; it wins on the phone) | `ios/` (a Swift package: `{n['type']}Core` + `{n['type']}Feature`) |"
           if n["ios"] else "")
    return f"""# {n['name']}

{n['description']}. An OwnWing extension, generated by `./ownwing ext new {n['id']}` from Pomodoro (the
example extension): it starts as Pomodoro under a new name (a focus timer with tasks, stats, an idle screen,
an accessory and a live activity, each person's own) and becomes {n['name']} as you replace its data and its
screens. The tutorial is `docs/extensions.md`.

It is an adaptive extension: it describes its screens as data and OwnWing's web, iPhone and Android apps
draw them with native controls, so it has no web UI code{'' if n['ios'] else ' and no iPhone package'}.

| Part | Where |
|---|---|
| The manifest OwnWing reads (`ui.entry` is its first screen) | `ownwing-extension.json` |
| Its screens, as data (built with `@ownwing/sdk/ui`) | `src/screens.ts`, answered under `/api/ui/` in `src/app.ts` |
| The web: the prebuilt renderer, served at its root | `src/app.ts` (`webRenderer`), built by `npm run web` |
| Sign-in with OwnWing (OpenID Connect, code + PKCE), the role, events | `src/app.ts` § 1–3, with `@ownwing/sdk` |
| The phone's sign-in (`POST /api/auth/phone`) and the JSON API the screens read | `src/app.ts`, shapes in `contract/` |
| The service every route, screen and tool calls (still the timer's: its rules, its tasks, its stats) | `src/pomodoro.ts`, `src/timer.ts`, `src/stats.ts` |
| An idle screen, an accessory bar, a live activity with alerts and controls | `idleScreen`, `accessoryScreen` in `src/screens.ts`; `src/live.ts` (`GET /api/live`); the manifest's `ui` |
| Its MCP server for coding agents (tools, a resource, subscriptions) | `src/mcp.ts`, mounted at the manifest's `mcp.path` in `src/app.ts` |
| What OwnWing's Home search finds in it | `GET /api/search` in `src/app.ts` (`@ownwing/sdk/search`), the manifest's `search`, `contract/search.json` |
| Its data: `/users/<username>/{n['name']}/` (each person's; `/data` is its own, unused yet) | `src/storage.ts` |
| Its words, in the person's language | `src/i18n.ts`, `src/locales/` (written by `tools/scripts/i18n/i18n`) |
| The launcher icon (a placeholder: draw its own with the ownwing-icons skill) | `.agents/brand/mark.mjs` → `icon.svg` |{ios}
| One container, no published ports | `Dockerfile`, `compose.yaml` |

## Roles

| Role | In the token's `scope` | Lets them |
|---|---|---|
| `{n['id']}.use` | `use` | use it, and keep their own data |

## Settings

| Variable | Default | What |
|---|---|---|
| `{n['env']}_PUBLIC_URL` | `https://{n['id']}.<OWNWING_DOMAIN>` | its own address, as browsers see it |
| `{n['env']}_CLIENT_ID` | `{n['id']}` | its client id at OwnWing (the manifest's `id`) |
| `{n['env']}_DATA`, `{n['env']}_USERS` | `/data`, `/users` | its own folder, people's folders |
| `{n['env']}_WEB` | `../web` next to `dist/server.js` | the web renderer's build |
| `OWNWING_ID_ISSUER`, `OWNWING_ID_TOKEN_URL`, `OWNWING_ID_PUBLIC_KEY` | from the stack | OwnWing (no key: sign-in refused) |

## Work on it

```sh
npm ci && npm test && npm run build      # or, from the repo: tools/scripts/agent/checks.sh {n['id']}
npm run web                              # the web renderer (packages/sdk/react) into ./web
./ownwing ext check extensions/{n['id']}
./ownwing ext preview {n['id']}          # its screens drawn on the web, against its dev server
docker build --build-context sdk=../../packages/sdk -t ownwing-{n['id']} .
```

New strings: `t("{n['key']}.<what>", "English")`, then `tools/scripts/i18n/i18n extract` (the ownwing-i18n skill).
Add it to an install with `./ownwing ext add extensions/{n['id']}`.
"""


def agents_md(n: dict) -> str:
    T, i = n["type"], n["id"]
    ios_rows = (f"""
| A native iPhone screen (only what blocks can't express; it wins over `ui` on the phone) | `ios/Sources/{T}Feature/` (views, `{T}Module.swift` for the hub card and dev route), data through `ios/Sources/{T}Core/` (models, API); test in `ios/Tests/` | `t("{n['key']}.ios.<what>", …)`; `tools/scripts/agent/swift.sh test`, then `tools/scripts/agent/mac.sh sim --route {i}/home` |
| A field the phone shows | the JSON in `src/app.ts`, `contract/{i}.json`, the model in `ios/Sources/{T}Core/`, its decoding test | optional fields, lenient decoding (the ownwing-contracts skill) |""" if n["ios"] else "")
    return f"""# {n['name']}: agent guide

An OwnWing extension (`./ownwing ext new {i}`, from Pomodoro). It is adaptive: it describes its screens as data
(`src/screens.ts`) and OwnWing's apps draw them natively; it has no web UI code{'' if n['ios'] else ' and no iPhone package'}. The repo's rules are in the root
`AGENTS.md`; the skills for this kind of work are `ownwing-extension-new`, `ownwing-extension-screens` (the blocks, expressions and
actions), `ownwing-extension-signin`{', `ownwing-extension-ios`' if n['ios'] else ''}, `ownwing-i18n` and `ownwing-icons`. Keep this file current: add a row to Common changes when a
change taught you where something lives.

Its own agent material is in `.agents/` (it travels with the extension; the core names none of it):
`.agents/parity.md` (its web ↔ iPhone table, updated with every feature change),
`.agents/i18n.json` (its catalogs), `.agents/skills/{i}-dev/` (its skill; add `{i}-<topic>`
skills beside it). `tools/scripts/agent/sync-agents.sh` links its skills into `.claude/skills/`.

## Common changes

| The change | Where, in order | Watch for |
|---|---|---|
| Its data (a new field, a new kind of item; it starts as Pomodoro's timer and tasks) | `src/storage.ts` (a person's data under `/users/<username>/{n['name']}/`), the service in `src/pomodoro.ts` (every route, screen and tool calls it), then the API in `src/app.ts`, the screens in `src/screens.ts`, `test/app.test.ts` | write through a temporary file and a rename; never trust a username from the request |
| A screen, or what is on it (a list, a row, a form, a button, a chart) | `src/screens.ts` (builders from `@ownwing/sdk/ui`: the extension skills explain the blocks, primitives, expressions and actions), its route under `/api/ui/` in `src/app.ts`, `test/app.test.ts` (it validates every screen: no errors, no warnings) | built per request in the person's language (`t.t("{n['key']}.<what>", "English")`); `serve()` refuses an invalid screen; see it with `./ownwing ext preview {i}`; the web, iPhone and Android draw it with no further work |
| An API route (what the screens or the phone read) | `src/app.ts`, its shape in `contract/{i}.json` + `contract/README.md`, a test | bearer or cookie session (`/api/auth/phone` for the phone); 401 JSON, not a redirect; every write needs the header `X-OwnWing-UI: 1` |
| A role or permission | `ownwing-extension.json` `auth.roles` (one role, `use`), `ROLE` and `hasScope(…)` in `src/app.ts`, a test | a changed manifest needs `./ownwing ext remove {i}` then `ext add` |
| The idle screen, the accessory bar, the live activity | `idleScreen`, `accessoryScreen` in `src/screens.ts`; `src/live.ts` and `GET /api/live` in `src/app.ts`; the manifest's `ui.accessory`, `ui.live` | the live document is plain data (no expressions), at most three controls; drop what the app doesn't need, and its manifest key |
| Files or images per person | `src/storage.ts`, a multipart route in `src/app.ts` | size cap, type by the first bytes, `nosniff`, served only to their owner |
| What the Home search finds | `GET /api/search` in `src/app.ts` (`rank`, `searchQuery`, `searchAnswer` from `@ownwing/sdk/search`), `contract/search.json`, a test | only what the person may see: their own items and the shared ones they may view; `url` a path on its own address; `docs/extensions.md` § Search |
| A tool or resource for coding agents (MCP) | `src/mcp.ts` (`ownwingTool` per action, a resource `ownwing://{i}/<kind>/<id>`), `test/mcp.test.ts`; the path is `mcp.path` in `ownwing-extension.json`, mounted in `src/app.ts` | `@ownwing/sdk/mcp` checks the gateway's token; a write tool is `access: "write"`; never take a person's session there; `docs/extensions.md` § Your extension in coding agents |
| A setting | `ownwing-extension.json` `settings`, read in `src/app.ts`, `compose.yaml` | name it `{n['env']}_…`; `./ownwing ext check` |
| Its icon | `.agents/brand/mark.mjs` (the ownwing-icons skill), then `node docs/brand/system/assets.mjs {i}` writes `icon.svg`{f' and `{T}Mark.swift`' if n['ios'] else ''} | ext remove + ext add to refresh the launcher |
| New or changed words | `t(…)` calls, then `tools/scripts/i18n/i18n extract`; English only, unless someone asked for a language (the ownwing-i18n skill) | never hand-edit `src/locales/` |
| Its listing (the feature graphic, the captioned screenshots on the web, iPhone and Android, light and dark, the descriptions, what's new) | `store/listing.json` (its words and shots), then `tools/scripts/app-listing/make.sh extensions/{i}` (the pictures, from its demo data in `scripts/demo-data.mjs`) (the ownwing-app-listing skill) | part of finishing every change: a change to its screens (`sources`), icon, manifest or demo data makes it stale, and `checks.sh {i}` fails (`{i}-listing`) until it is made again; a new version needs its `whatsNew` |
| The web renderer it serves, or its look | not this extension's: `packages/sdk/react` (`tools/agent/trees/ui.md`) draws every extension's screens; this one serves its build (`npm run web`, the `Dockerfile`'s `web` stage) | a look that only this extension needs is a screen made from primitives, not a fork of the renderer |{ios_rows}

## See it

```sh
tools/scripts/agent/checks.sh {i} i18n{' swift' if n['ios'] else ''}           # tests, build, its listing, catalogs
./ownwing ext check extensions/{i}
npm run web && npm run build            # the renderer into ./web, then dist/server.js
./ownwing ext preview {i}                # prints the two variables to start it with, then draws its screens
```

In a stack: a throwaway install (`tools/agent/trees/stack.md` § Testing), then `./ownwing ext add extensions/{i} --yes`.
"""


def write_agents(n: dict, dest: str):
    """extensions/<id>/.agents/: parity.md, i18n.json and the starter skill <id>-dev."""
    id_, name, T = n["id"], n["name"], n["type"]
    ag = os.path.join(dest, ".agents")
    os.makedirs(os.path.join(ag, "skills", f"{id_}-dev"))
    apps = [{"id": id_, "name": f"{name} (extension)", "catalog": "src/locales", "code": ["src"]}]
    if n["ios"]:
        apps.append({"id": f"{id_}-ios", "name": f"{name} for iPhone (the extension's own module)",
                     "catalog": f"ios/Sources/{T}Feature/Locales", "code": ["ios/Sources"]})
    open(os.path.join(ag, "i18n.json"), "w", encoding="utf-8").write(pretty({"apps": apps}) + "\n")

    today = __import__("datetime").date.today().isoformat()
    ios_cell = "✅"  # its screens are drawn natively by the iPhone app (a compiled module, with --ios, wins there)
    open(os.path.join(ag, "parity.md"), "w", encoding="utf-8").write(f"""# {name}: web ↔ iPhone parity

Update in the same commit as any feature change (the repo's rule; the legend is the core's
`tools/agent/parity.md`): ✅ both · 🌐 web only (reason) · 📱 iOS only · ⏳ planned (date added).

| Feature | Web | iOS | Notes |
|---|---|---|---|
| Sign in with OwnWing; its screens: the example's timer, tasks, stats and settings, an idle screen, an accessory and a live activity (as generated) | ✅ | {ios_cell} | generated {today} by `./ownwing ext new {id_}`; replace with its real features as they land |
""")

    ios = ", its iPhone module" if n["ios"] else ""
    open(os.path.join(ag, "skills", f"{id_}-dev", "SKILL.md"), "w", encoding="utf-8").write(f"""---
name: {id_}-dev
description: "Use when a task names {name} or touches extensions/{id_} (an OwnWing extension): its data, screens, API, roles, settings, words{ios}. Points to its guide, parity table and catalogs."
---

# {name}

Read `extensions/{id_}/AGENTS.md` first: Common changes says where each kind of change goes, See it
how to check and run it. Then, as the change needs:

- `extensions/{id_}/.agents/parity.md`: its web ↔ iPhone table; update it in the same commit.
- `extensions/{id_}/.agents/i18n.json`: its catalogs (`tools/scripts/i18n/i18n extract` reads it).
- `ownwing-extension-screens`: the blocks, primitives, expressions and actions its screens are made of.
- The repo's skills for the kind of work: `ownwing-extension-signin`, `ownwing-contracts`,
  `ownwing-i18n`, `ownwing-icons`{', `ownwing-extension-ios`' if n['ios'] else ''}.
- `ownwing-app-listing`: its Community apps presentation (`store/`: the descriptions, what's new, a feature graphic and
  captioned screenshots on the web, iPhone and Android, light and dark). Making {name}, and finishing any change to
  its screens, icon, manifest or demo data, includes making it again, unasked: `tools/scripts/agent/checks.sh {id_}`
  fails while it is missing or stale.
- Finish with `ownwing-workflow`.

This skill grows with {name}: put depth in `references/<topic>.md` here, or a sibling skill
`.agents/skills/{id_}-<topic>/` (its folder starts with `{id_}-`; `tools/scripts/agent/sync-agents.sh`
links it into `.claude/skills/`).
""")


def main(argv=None):
    p = argparse.ArgumentParser(prog="./ownwing ext new", description="A new extension in extensions/<id>, from Pomodoro.")
    p.add_argument("id", help="2-24 of a-z, 0-9 and -, starting with a letter: the folder, client id, host and service")
    p.add_argument("--name", help='what people see (default: the id in words, "recipe-box" → "Recipe Box")')
    p.add_argument("--color", help="the launcher tile's colour, #RRGGBB (default: a hue no app uses)")
    p.add_argument("--description", help="one line under its name")
    p.add_argument("--order", type=int, help="its place in the launcher (default: after every extension)")
    p.add_argument("--ios", action="store_true", help="also a compiled iPhone module in extensions/<id>/ios, for what screens can't express (it wins on the phone)")
    p.add_argument("--no-extract", action="store_true", help=argparse.SUPPRESS)
    a = p.parse_args(argv)

    # ── validate everything before touching anything
    id_ = a.id
    if not re.fullmatch(r"[a-z][a-z0-9-]{1,23}", id_) or id_.endswith("-") or "--" in id_:
        die(f"{id_!r}: an id is 2-24 of a-z, 0-9 and -, starting with a letter, no -- and not ending in - (it is also a host name)")
    if id_ in RESERVED or id_.startswith("ownwing"):
        die(f"{id_!r} belongs to OwnWing itself: choose another id (ownwing… names the core's skills)")
    if os.path.exists(os.path.join(REPO, "extensions", id_)):
        die(f"extensions/{id_} already exists")
    taken = {m.get("id"): d for d, m in manifests()}
    if id_ in taken:
        die(f"{id_!r} is already the id of {os.path.relpath(taken[id_], REPO)}")
    apps_path = os.path.join(REPO, "tools", "i18n", "apps.json")
    apps = json.load(open(apps_path, encoding="utf-8"))
    # i18n ids are one namespace: the core's (tools/i18n/apps.json) and every extension's own .agents/i18n.json
    i18n_ids = {x["id"]: "tools/i18n/apps.json" for x in apps["apps"]}
    for f in glob.glob(os.path.join(REPO, "extensions", "*", ".agents", "i18n.json")):
        try:
            i18n_ids.update({x["id"]: os.path.relpath(f, REPO) for x in json.load(open(f, encoding="utf-8")).get("apps", [])})
        except (OSError, ValueError, AttributeError, KeyError, TypeError):
            pass
    for want in (id_, f"{id_}-ios"):
        if want in i18n_ids:
            die(f"{i18n_ids[want]} already has an app {want!r}")
    name = a.name if a.name is not None else " ".join(w.capitalize() for w in id_.split("-"))
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 ._-]{0,39}", name) or name.endswith((" ", ".")):
        die(f"--name {name!r}: 1-40 of letters, digits, spaces, . _ and - (it is also each person's folder name)")
    if any(m.get("name", "").lower() == name.lower() for _, m in manifests()):
        die(f"--name {name!r} is already an extension's name")
    description = a.description if a.description is not None else "Yours, on every device"
    if not (0 < len(description) <= 120) or re.search(r'["\\{}<>#]', description):
        die("--description: one line, at most 120 characters, without \" \\ { } < > #")
    used = {m.get("launcher", {}).get("color", "").upper() for _, m in manifests()}
    if a.color is None:
        free = [c for c in FREE_HUES if c not in used] or FREE_HUES
        color = free[sum(id_.encode()) % len(free)]
    else:
        color = a.color.upper()
        if not re.fullmatch(r"#[0-9A-F]{6}", color):
            die(f"--color {a.color!r}: #RRGGBB")
        if bright(color) != color:
            print(f"ownwing: {color} is too dark for a logo's ink line; using {bright(color)}", file=sys.stderr)
            color = bright(color)
    orders = [m.get("launcher", {}).get("order", 0) for _, m in manifests()]
    order = a.order if a.order is not None else (max(orders + [0]) // 10 + 1) * 10
    parts = id_.split("-")
    n = {
        "id": id_, "name": name, "description": description, "color": color, "order": order, "ios": a.ios,
        "key": id_.replace("-", "_"), "env": id_.replace("-", "_").upper(),
        "type": "".join(w.capitalize() for w in parts), "camel": parts[0] + "".join(w.capitalize() for w in parts[1:]),
    }
    if not os.path.isfile(os.path.join(TEMPLATE, "ownwing-extension.json")):
        die("extensions/pomodoro (the template) is missing")
    if a.ios and not os.path.isfile(os.path.join(IOS_TEMPLATE, "Package.swift")):
        die("tools/templates/extension-ios is missing")

    dest = os.path.join(REPO, "extensions", id_)
    saved = {}  # the core files it may rewrite (the iPhone wiring), put back on failure
    for f in ("clients/ios/Extensions.yml", "clients/ios/OwnWing/App/Extensions.swift"):
        if os.path.exists(os.path.join(REPO, f)):
            saved[os.path.join(REPO, f)] = open(os.path.join(REPO, f), encoding="utf-8").read()
    try:
        generate(n, dest, a.no_extract)
    except BaseException as e:  # put everything back: nothing half-made
        shutil.rmtree(dest, ignore_errors=True)
        link = os.path.join(REPO, "clients", "ExtensionPackages", id_)  # extensions.sh's link to it
        if os.path.islink(link):
            os.remove(link)
        for f, text in saved.items():
            open(f, "w", encoding="utf-8").write(text)
        if not a.no_extract:
            subprocess.run([sys.executable, os.path.join(REPO, "tools", "scripts", "i18n", "i18n.py"), "build"], cwd=REPO, capture_output=True)
        if isinstance(e, SystemExit):
            raise
        die(f"ext new failed, nothing changed: {e}")

    # its agent material attached: the skill linked into .claude/skills/, tools/agent/extensions.md (git-ignored)
    sync = subprocess.run(["bash", os.path.join(REPO, "tools", "scripts", "agent", "sync-agents.sh"), "--quiet"], cwd=REPO, capture_output=True, text=True)
    if sync.returncode != 0:
        print("ownwing: tools/scripts/agent/sync-agents.sh:\n" + sync.stderr, file=sys.stderr)

    rel = f"extensions/{id_}"
    ios = n["ios"]
    T = n["type"]
    native = f"; the compiled iPhone module: ios/Sources/{T}Core (models, API) and {T}Feature, tests in ios/Tests" if ios else ""
    print(f"""
made {rel}: {name} ({id_}), launcher {color}, order {order}, adaptive (screens in src/screens.ts){', with a compiled iPhone module' if ios else ''}
  its agent material: {rel}/AGENTS.md, .agents/parity.md, .agents/i18n.json ({id_}{f', {id_}-ios' if ios else ''}), .agents/skills/{id_}-dev (linked in .claude/skills/){f'; clients/ios/Extensions.yml, clients/ExtensionPackages/{id_} and clients/ios/OwnWing/App/Extensions.swift' if ios else ''}

Next:
  1. Check it:   tools/scripts/agent/checks.sh {id_} i18n{' swift' if ios else ''}   (or: cd {rel} && npm ci && npm test && npm run build)
                 ./ownwing ext check {rel}
  2. Make it {name}: replace Pomodoro's timer and tasks with your data in {rel}/src/storage.ts and the
     service (src/pomodoro.ts, src/timer.ts, src/stats.ts), the API routes in src/app.ts (keep §§ 1-3 and
     /api/auth/phone), contract/{id_}.json and its README, and its screens in src/screens.ts and src/live.ts
     (builders from @ownwing/sdk/ui; the ownwing-extension-screens skill explains the blocks); tests in
     test/app.test.ts, test/timer.test.ts and test/mcp.test.ts{native}.
     Roles: ownwing-extension.json auth.roles (and ROLE, hasScope(…) in src/app.ts).
     See it: npm run web && npm run build, then ./ownwing ext preview {id_} (it prints how to start the server).
  3. Its icon is a placeholder: draw its own in .agents/brand/mark.mjs (the ownwing-icons skill), then
     node docs/brand/system/assets.mjs {id_}
  4. New strings: tools/scripts/i18n/i18n extract (English is enough; another language: the ownwing-i18n skill).
  5. Its listing, once its screens are real: the ownwing-app-listing skill (store/listing.json, then
     tools/scripts/app-listing/make.sh {rel}); checks.sh {id_} fails until it exists and after its screens change.
  6. Try it in a stack: ./ownwing ext add {rel}  (docs/extensions.md § 7).{'''
  7. On a Mac: tools/scripts/agent/mac.sh sim --route hub --route ''' + id_ + '/home' if ios else ''}
""")


def generate(n, dest, no_extract):
    id_, name = n["id"], n["name"]
    # ── the web app: Pomodoro, renamed
    def skip(folder, names):  # builds, Pomodoro's translations (re-extracted below), its README, guide and agent material (rewritten), its listing (the app makes its own)
        top = os.path.abspath(folder) == os.path.abspath(TEMPLATE)
        return [x for x in names if x in ("node_modules", "dist", "web", "locales", ".DS_Store") or (top and x in ("README.md", "AGENTS.md", "CLAUDE.md", ".agents", "store"))]
    shutil.copytree(TEMPLATE, dest, ignore=skip)
    for root, _, files in os.walk(dest):
        for f in files:
            path = os.path.join(root, f)
            if is_text(path) and f != "ownwing-extension.json":
                text = open(path, encoding="utf-8").read()
                new = rename_pomodoro(text, n)
                if new != text:
                    open(path, "w", encoding="utf-8").write(new)
    os.rename(os.path.join(dest, "contract", "pomodoro.json"), os.path.join(dest, "contract", f"{id_}.json"))
    pkg_path = os.path.join(dest, "package.json")
    pkg = json.load(open(pkg_path, encoding="utf-8"))
    pkg["description"] = f"{name}: an OwnWing extension, described as screens"
    open(pkg_path, "w", encoding="utf-8").write(json.dumps(pkg, indent=2, ensure_ascii=False) + "\n")
    os.makedirs(os.path.join(dest, "src", "locales"), exist_ok=True)

    m = json.load(open(os.path.join(TEMPLATE, "ownwing-extension.json"), encoding="utf-8"))
    m.update({"id": id_, "name": name, "description": n["description"], "version": "0.1.0", "host": id_, "service": f"{id_}:3000"})
    m["launcher"] = {"icon": "icon.svg", "color": n["color"], "order": n["order"]}
    m["storage"] = {"perPerson": name}
    m["settings"] = [{"env": f"{n['env']}_PUBLIC_URL", "label": f"Its own address (default https://{id_}.<your domain>)", "optional": True}]
    if n["ios"]:
        m["ios"] = {"module": f"{n['type']}Module", "product": f"{n['type']}Feature"}
    open(os.path.join(dest, "ownwing-extension.json"), "w", encoding="utf-8").write(pretty(m) + "\n")
    open(os.path.join(dest, "icon.svg"), "w", encoding="utf-8").write(ICON.replace("{color}", n["color"]) + "\n")
    os.makedirs(os.path.join(dest, ".agents", "brand"), exist_ok=True)
    swift = f"ios/Sources/{n['type']}Feature/{n['type']}Mark.swift"
    open(os.path.join(dest, ".agents", "brand", "mark.mjs"), "w", encoding="utf-8").write(MARK.format(
        name=name, id=id_, color=n["color"], and_swift=f" and {swift}" if n["ios"] else "", swift=f"\n  swift: '{swift}'," if n["ios"] else ""))
    open(os.path.join(dest, "README.md"), "w", encoding="utf-8").write(readme(n))
    # its agent guide (docs-paths.py requires a Common changes table for every app and extension)
    open(os.path.join(dest, "AGENTS.md"), "w", encoding="utf-8").write(agents_md(n))
    open(os.path.join(dest, "CLAUDE.md"), "w", encoding="utf-8").write("@AGENTS.md\n")

    # ── the iPhone module
    if n["ios"]:
        for root, _, files in os.walk(IOS_TEMPLATE):
            for f in files:
                src = os.path.join(root, f)
                out = os.path.join(dest, "ios", fill(os.path.relpath(src, IOS_TEMPLATE), n))
                os.makedirs(os.path.dirname(out), exist_ok=True)
                if is_text(src):
                    open(out, "w", encoding="utf-8").write(fill(open(src, encoding="utf-8").read(), n))
                else:
                    shutil.copyfile(src, out)
        os.makedirs(os.path.join(dest, "ios", "Sources", f"{n['type']}Feature", "Locales"), exist_ok=True)

    # ── its own agent material (ADR 0009): no core file names it. Its catalogs are found by
    # `tools/scripts/i18n/i18n extract` from .agents/i18n.json (paths relative to the extension's folder),
    # its name is kept as written from its manifest, its parity table is its own
    write_agents(n, dest)

    if not no_extract:
        r = subprocess.run([sys.executable, os.path.join(REPO, "tools", "scripts", "i18n", "i18n.py"), "extract"], cwd=REPO, capture_output=True, text=True)
        if r.returncode != 0:
            raise RuntimeError("tools/scripts/i18n/i18n extract:\n" + r.stderr)
    if n["ios"]:
        r = subprocess.run(["bash", os.path.join(REPO, "clients", "ios", "scripts", "extensions.sh")], cwd=REPO, capture_output=True, text=True)
        if r.returncode != 0:
            raise RuntimeError("clients/ios/scripts/extensions.sh:\n" + r.stderr)


if __name__ == "__main__":
    main()
