# Writes the web apps' icon files from marks.py (OwnWing ID's own, from the brand SVGs): Photos, Files, Notes, Calendar (with Reminders), Contacts,
# the launcher icons OwnWing ID serves
# for the core apps, and each extension's, by the web_icons(k) of its .agents/brand/mark.py (an
# extension may also make its own from its .agents/brand/mark.svg).
#   PW=<a node_modules/playwright> python3 docs/brand/tools/web-icons.py [photos files notes calendar contacts auth <extension id>…]
# Rounded tiles (icon.svg, 192, 512, favicons) keep their transparent corners; the touch icon and the
# maskable icon are full bleed and opaque (iOS and Android round them; iOS fills transparency black).
import io, os, subprocess, sys, tempfile, types
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from marks import tile, glyph, EXTENSIONS

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
PNG = os.path.join(ROOT, "docs", "brand", "tools", "png.cjs")

def png(svg, size, opaque=False):
    with tempfile.TemporaryDirectory() as d:
        src, out = os.path.join(d, "in.svg"), os.path.join(d, "out.png")
        open(src, "w").write(svg)
        subprocess.run(["node", PNG, src, out, str(size)], check=True)
        im = Image.open(out); im.load()
    return im.convert("RGB") if opaque else im.convert("RGBA")

def save(im, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path, optimize=True); print(os.path.relpath(path, ROOT))

def write(path, text):
    open(path, "w").write(text + "\n"); print(os.path.relpath(path, ROOT))

def ico(app, path, sizes=(16, 32, 48)):
    """A PNG-in-ICO favicon, one rounded tile per size."""
    frames = [png(tile(app), s) for s in sizes]
    frames[-1].save(path, format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])
    print(os.path.relpath(path, ROOT))

def vite_app(app, folder):
    """Photos and Files (Vite): public/icons/."""
    d = os.path.join(ROOT, folder, "public", "icons")
    write(os.path.join(d, "icon.svg"), tile(app))
    save(png(tile(app), 192), os.path.join(d, "icon-192.png"))
    save(png(tile(app), 512), os.path.join(d, "icon-512.png"))
    save(png(tile(app, full=True, scale=0.8), 512, opaque=True), os.path.join(d, "maskable-512.png"))
    save(png(tile(app, full=True), 180, opaque=True), os.path.join(d, "apple-touch-icon.png"))

def flat_app(folder, apps):
    """Calendar (Calendar and Reminders, one web app) and Contacts: public/<app>.svg, the favicon its
    index.html (and theme.js, for Reminders) names, and public/<app>-touch.png, the full-bleed 180."""
    d = os.path.join(ROOT, folder, "public")
    for app in apps:
        write(os.path.join(d, f"{app}.svg"), tile(app))
        save(png(tile(app, full=True), 180, opaque=True), os.path.join(d, f"{app}-touch.png"))

def extension(app):
    """An extension's own icons: its mark.py's web_icons(k), with the family's tools."""
    here, mod = EXTENSIONS[app]
    if not hasattr(mod, "web_icons"):
        sys.exit(f"{os.path.relpath(here, ROOT)}/.agents/brand/mark.py has no web_icons(k): nothing to write")
    mod.web_icons(types.SimpleNamespace(here=here, root=ROOT, tile=tile, glyph=glyph, png=png, save=save, write=write, ico=ico))

def auth():
    """OwnWing ID's own web icons, from OwnWing's mark (docs/brand/ownwing-mark.svg, the rounded tile, and
    ownwing-icon.svg, the full-bleed one; both are the owner's drawing, not in marks.py): favicon.svg,
    favicon.png 64, icon-192/512, icon-maskable-512 (glyph at 80 %), apple-touch-icon 180, then its
    launcher icons for the core apps and any other app (GET /api/apps)."""
    brand = os.path.join(ROOT, "docs", "brand")
    mark, bleed = (open(os.path.join(brand, f)).read() for f in ("ownwing-mark.svg", "ownwing-icon.svg"))
    pub = os.path.join(ROOT, "apps", "auth", "web", "public")
    write(os.path.join(pub, "favicon.svg"), mark.rstrip("\n"))
    save(png(mark, 64), os.path.join(pub, "favicon.png"))
    save(png(mark, 192), os.path.join(pub, "icon-192.png"))
    save(png(mark, 512), os.path.join(pub, "icon-512.png"))
    i = bleed.index("<g transform=")
    small = bleed[:i] + '<g transform="translate(60 60) scale(0.8) translate(-60 -60)">' + bleed[i:].replace("</svg>", "</g></svg>")
    save(png(small, 512, opaque=True), os.path.join(pub, "icon-maskable-512.png"))
    save(png(bleed, 180, opaque=True), os.path.join(pub, "apple-touch-icon.png"))
    d = os.path.join(ROOT, "apps", "auth", "web", "public", "icons")
    for app in ("photos", "files", "notes", "calendar", "reminders", "contacts", "app"):
        svg = tile(app); head, rest = svg.split(">", 1)
        write(os.path.join(d, f"{app}.svg"), f"{head}>\n  <!-- the launcher icon OwnWing ID serves for {'any other app' if app == 'app' else app} (GET /api/apps); docs/brand/tools/marks.py -->\n  {rest}")

if __name__ == "__main__":
    core = {"photos": lambda: vite_app("photos", "apps/photos/web"),
            "files": lambda: vite_app("files", "apps/files/web"),
            "notes": lambda: vite_app("notes", "apps/notes/web"),
            "calendar": lambda: flat_app("apps/calendar/web", ("calendar", "reminders")),
            "contacts": lambda: flat_app("apps/contacts/web", ("contacts",)), "auth": auth}
    todo = sys.argv[1:] or [*core, *(e for e, (_, m) in EXTENSIONS.items() if hasattr(m, "web_icons"))]
    for t in todo:
        if t in core:
            core[t]()
        elif t in EXTENSIONS:
            extension(t)
        else:
            sys.exit(f"{t}: one of {', '.join([*core, *EXTENSIONS])}")
