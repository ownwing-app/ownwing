# The OwnWing family: each app on its own gradient tile, a bold white glyph, one pale accent
# (.claude/skills/ownwing-icons). Every surface draws from these shapes on the 120-unit grid.
#   python3 docs/brand/tools/marks.py                      writes docs/brand/<app>-mark.svg and each extension's mark
#   python3 docs/brand/tools/marks.py <app> <variant>      prints one variant: tile (rounded, the web's icon.svg),
#        bleed (full bleed: touch icons, PWA), maskable (full bleed, the glyph at 80 %), glyph (no tile,
#        cropped to 12..108: a logo on someone else's tile)
# An extension draws its own mark in extensions/<folder>/.agents/brand/mark.py (below, EXTENSIONS).
import sys, os
W="#FFFFFF"
def st(d, c, w=10, cap="round"): return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="{cap}" stroke-linejoin="round"/>'
def fl(d, c, rule="nonzero"): return f'<path d="{d}" fill="{c}" fill-rule="{rule}"/>'
def rr(x, y, w, h, r):
    """A rounded rectangle as a closed path (a sub-path of a cut-out)."""
    return (f"M{x+r:g} {y:g} H{x+w-r:g} A{r:g} {r:g} 0 0 1 {x+w:g} {y+r:g} V{y+h-r:g} A{r:g} {r:g} 0 0 1 {x+w-r:g} {y+h:g} "
            f"H{x+r:g} A{r:g} {r:g} 0 0 1 {x:g} {y+h-r:g} V{y+r:g} A{r:g} {r:g} 0 0 1 {x+r:g} {y:g} Z")
def circ(cx, cy, r): return f"M{cx-r:g} {cy:g} A{r:g} {r:g} 0 1 0 {cx+r:g} {cy:g} A{r:g} {r:g} 0 1 0 {cx-r:g} {cy:g} Z"
# The new apps' paths (every surface draws these: marks.tsx, AppMark.swift, the Android drawables).
# Calendar: the header 26..94 × 31..49, notched 3 units around each ring (rings 42..50 and 70..78, 22..40);
# the page 26..94 × 53..97, three by two days and today (a circle) cut through it
CAL_HEADER="M26 49 V43 A12 12 0 0 1 38 31 H39 V36 A7 7 0 0 0 53 36 V31 H67 V36 A7 7 0 0 0 81 36 V31 H82 A12 12 0 0 1 94 43 V49 Z"
CAL_PAGE=("M26 53 H94 V85 A12 12 0 0 1 82 97 H38 A12 12 0 0 1 26 85 Z "
          + " ".join(rr(x, y, 12, 10, 3) for x, y in ((35, 62), (54, 62), (35, 78), (54, 78), (73, 78)))
          + " " + circ(79, 67, 7))
# Reminders: three rows 25 apart (35, 60, 85); circles at x 36, r 11; bars 10 high from x 56
REM_DONE=(circ(36, 35, 11) + " M29.586 36.914 L33.086 40.414 A2 2 0 0 0 35.962 40.365 L42.962 32.865 "
          "A2 2 0 0 0 40.038 30.135 L34.45 36.122 L32.414 34.086 A2 2 0 0 0 29.586 36.914 Z")  # the tick, 4 wide
REM_LIST=(rr(56, 30, 40, 10, 5) + " " + circ(36, 60, 11) + " " + circ(36, 60, 5) + " " + rr(56, 55, 40, 10, 5)
          + " " + circ(36, 85, 11) + " " + circ(36, 85, 5) + " " + rr(56, 80, 28, 10, 5))
# Contacts: the card 24..84 × 24..96, a head and shoulders cut through it; the tabs 88..96
CON_CARD=(rr(24, 24, 60, 72, 12) + " " + circ(54, 48, 10)
          + " M37 80 A17 17 0 0 1 71 80 V82 A3 3 0 0 1 68 85 H40 A3 3 0 0 1 37 82 Z")
CON_TABS=" ".join(rr(88, y, 8, 12, 4) for y in (34, 54, 74))
APPS={
 # Photos: a pale sun over two soft white hills, in a rounded frame
 "photos": dict(name="Photos", top="#FFD54A", bottom="#FF9F0A", pale="#FFF1C4", glyph=lambda P:
    st("M38 30 H82 A14 14 0 0 1 96 44 V76 A14 14 0 0 1 82 90 H38 A14 14 0 0 1 24 76 V44 A14 14 0 0 1 38 30 Z", W, 9)
   +f'<circle cx="74" cy="48" r="8" fill="{P}"/>'
   +'<defs><clipPath id="pf"><rect x="26" y="32" width="68" height="56" rx="12"/></clipPath></defs>'
   +'<g clip-path="url(#pf)">'+fl("M20 96 V90 L50 61 A4 4 0 0 1 56 61 L66 73 L73 66 A4 4 0 0 1 79 66 L100 90 V96 Z", W)+'</g>'),
 # Files: a folder (OwnWing's folder) holding a pale sheet
 "files": dict(name="Files", top="#8A93FF", bottom="#4B57F0", pale="#DADDFF", glyph=lambda P:
    fl("M44 30 H76 A6 6 0 0 1 82 36 V58 H38 V36 A6 6 0 0 1 44 30 Z", P)
   +fl("M28 86 V50 A7 7 0 0 1 35 43 H50 A5 5 0 0 1 54 45 L58 49 H85 A7 7 0 0 1 92 56 V86 A8 8 0 0 1 84 94 H36 A8 8 0 0 1 28 86 Z M50 66 H70 A4 4 0 0 1 70 74 H50 A4 4 0 0 1 50 66 Z", W, "evenodd")),
 # Notes: a white page with three lines cut through it, under a pale binding
 "notes": dict(name="Notes", top="#FFA05C", bottom="#F2711C", pale="#FFE2CC", glyph=lambda P:
    fl("M43 20 H77 A7 7 0 0 1 77 34 H43 A7 7 0 0 1 43 20 Z", P)
   +fl("M39 28 H81 A11 11 0 0 1 92 39 V87 A11 11 0 0 1 81 98 H39 A11 11 0 0 1 28 87 V39 A11 11 0 0 1 39 28 Z"
       " M43.5 48 H76.5 A3.5 3.5 0 0 1 76.5 55 H43.5 A3.5 3.5 0 0 1 43.5 48 Z"
       " M43.5 61 H76.5 A3.5 3.5 0 0 1 76.5 68 H43.5 A3.5 3.5 0 0 1 43.5 61 Z"
       " M43.5 74 H62.5 A3.5 3.5 0 0 1 62.5 81 H43.5 A3.5 3.5 0 0 1 43.5 74 Z", W, "evenodd")),
 # Calendar: a white page on two white rings, a pale header notched around them, the days cut
 # through the page and today a round cut
 "calendar": dict(name="Calendar", top="#FF7A6B", bottom="#E5383B", pale="#FFDAD5", glyph=lambda P:
    fl(CAL_HEADER, P)
   +fl("M42 26 A4 4 0 0 1 50 26 V36 A4 4 0 0 1 42 36 Z M70 26 A4 4 0 0 1 78 26 V36 A4 4 0 0 1 70 36 Z", W)
   +fl(CAL_PAGE, W, "evenodd")),
 # Reminders: a checklist, the first circle pale and ticked (the tick cut through), two open circles
 "reminders": dict(name="Reminders", top="#4FD8C4", bottom="#0FA394", pale="#CDF5EF", glyph=lambda P:
    fl(REM_DONE, P, "evenodd")
   +fl(REM_LIST, W, "evenodd")),
 # Contacts: an address book's card, a person cut through it, three pale index tabs
 "contacts": dict(name="Contacts", top="#A6B4CA", bottom="#5A6A84", pale="#E2E8F1", glyph=lambda P:
    fl(CON_TABS, P)
   +fl(CON_CARD, W, "evenodd")),
}
# The neutral graphite tiles. plain: the iPhone's module that brings no mark (AppMark's .plain; no
# file of its own). app: OwnWing ID's launcher icon for any app it has no mark for, four squares, one pale.
APPS["plain"]=dict(name="Plain", top="#8E8E93", bottom="#636366", pale="#FFFFFF", glyph=lambda P:
    f'<rect x="36" y="36" width="48" height="48" rx="13" fill="{W}"/>')
APPS["app"]=dict(name="App", top="#8E8E93", bottom="#636366", pale="#E5E5EA", glyph=lambda P:
    f'<rect x="28" y="28" width="28" height="28" rx="9" fill="{W}"/><rect x="64" y="28" width="28" height="28" rx="9" fill="{W}"/>'
    f'<rect x="28" y="64" width="28" height="28" rx="9" fill="{W}"/><rect x="64" y="64" width="28" height="28" rx="9" fill="{P}"/>')

def tile(app, full=False, scale=1):
    a=APPS[app]; gid=f"g{app}"
    rx = '' if full else ' rx="28"'
    bg=f'<rect width="120" height="120"{rx} fill="url(#{gid})"/>'
    g=a["glyph"](a["pale"])
    if scale!=1: g=f'<g transform="translate(60 60) scale({scale:g}) translate(-60 -60)">{g}</g>'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120"><defs><linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{a["top"]}"/><stop offset="1" stop-color="{a["bottom"]}"/></linearGradient></defs>{bg}{g}</svg>')

def glyph(app):
    """The glyph alone (white, pale accent), cropped to 12..108: a logo on a tile drawn by someone else."""
    a=APPS[app]
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="12 12 96 96">{a["glyph"](a["pale"])}</svg>'

NOTES={
 "photos": "Photos: a pale sun over soft white hills, in a rounded frame.",
 "files": "Files: OwnWing's folder, holding a pale sheet.",
 "notes": "Notes: a white page with three lines cut through it, under a pale binding.",
 "calendar": "Calendar: a white page on two rings under a pale header, its days and today cut through it.",
 "reminders": "Reminders: a checklist, the first circle pale and ticked, two open circles.",
 "contacts": "Contacts: an address book's card with a person cut through it, three pale index tabs.",
}
FILES={a: f"docs/brand/{a}-mark.svg" for a in ("photos", "files", "notes", "calendar", "reminders", "contacts")}

# Each extension's own mark: extensions/<folder>/.agents/brand/mark.py, run with st, fl and W in scope,
# defines MARK (the keys of an APPS entry; its name is the manifest's), NOTE, FILE (its mark file, from
# the extension's folder) and, optionally, web_icons(k) (docs/brand/tools/web-icons.py <id>). Its key here is
# the manifest's id (ownwing-extension.json): `marks.py <id> tile`. An extension without one keeps
# its launcher icon as the drawing itself (Pomodoro, extensions/pomodoro/icon.svg).
ROOT=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
EXTENSIONS={}  # id -> (its folder, its mark.py as a module)
def _extensions():
    import importlib.util, json
    base=os.path.join(ROOT, "extensions")
    for f in sorted(os.listdir(base)) if os.path.isdir(base) else []:
        here=os.path.join(base, f); src=os.path.join(here, ".agents", "brand", "mark.py"); man=os.path.join(here, "ownwing-extension.json")
        if not (os.path.isfile(src) and os.path.isfile(man)):
            continue
        m=json.load(open(man, encoding="utf-8"))
        spec=importlib.util.spec_from_file_location(f"ownwing_mark_{f.replace('-', '_')}", src)
        mod=importlib.util.module_from_spec(spec); mod.st, mod.fl, mod.W = st, fl, W
        spec.loader.exec_module(mod)
        if mod.MARK.get("name") != m.get("name"):  # a mark copied from another extension draws someone else
            print(f"extensions/{f}/.agents/brand/mark.py draws {mod.MARK.get('name')!r}, not {m.get('name')!r}: skipped", file=sys.stderr)
            continue
        if m["id"] in APPS:
            sys.exit(f"extensions/{f}: a mark named {m['id']!r} exists already")
        APPS[m["id"]]=mod.MARK; NOTES[m["id"]]=mod.NOTE; EXTENSIONS[m["id"]]=(here, mod)
        FILES[m["id"]]=os.path.relpath(os.path.join(here, mod.FILE), ROOT)
_extensions()

def mark_file(app):
    svg=tile(app); head, rest = svg.split(">", 1)
    return f'{head}>\n  <!-- {NOTES[app]} OwnWing icon style: .claude/skills/ownwing-icons -->\n  {rest}\n'

if __name__=="__main__":
    if len(sys.argv)==3:
        app, v = sys.argv[1:]
        out={"tile": lambda: tile(app), "bleed": lambda: tile(app, full=True), "maskable": lambda: tile(app, full=True, scale=0.8),
             "glyph": lambda: glyph(app)}[v]()
        print(out)
    else:
        for app, f in FILES.items():
            os.makedirs(os.path.dirname(os.path.join(ROOT, f)), exist_ok=True)
            open(os.path.join(ROOT, f), "w").write(mark_file(app)); print(f)
