#!/usr/bin/env python3
"""OwnWing Drive's icons (clients/drive/), from OwnWing's own:

- the app icon: the iPhone's full-bleed tile (clients/ios/OwnWing/Resources/Assets.xcassets/
  AppIcon.appiconset/icon-1024.png), shaped as macOS draws an app icon (an 824-point rounded square
  on a 1024 canvas, a soft shadow under it) for the Mac's `AppIcon.icns`, and as a rounded tile at
  every size Windows asks for in `OwnWing.ico` (the tray, File Explorer's drive, the .exe);
- the menu-bar glyph: the symbol of ownwing-logo.svg (the cloud, the folder with its keyhole, the
  wing) in black on transparent, a template image macOS tints for a light or dark bar, 15 points
  high (`MenuBar.png`, `MenuBar@2x.png`).
- Finder's sidebar symbol: the same symbol as a custom SF Symbol (`Symbols.xcassets`,
  `FileProviderDomainSymbol`), the File Provider's icon under Locations.

    PW=<a node_modules/playwright> python3 docs/brand/tools/drive-icons.py

Needs Pillow and Node with Playwright (for the SVG). Never edit its output by hand.
"""
import os
import re
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
TILE_SRC = os.path.join(ROOT, "clients/ios/OwnWing/Resources/Assets.xcassets/AppIcon.appiconset/icon-1024.png")
LOGO = os.path.join(ROOT, "docs/brand/ownwing-logo.svg")
PNG = os.path.join(ROOT, "docs/brand/tools/png.cjs")
MAC = os.path.join(ROOT, "clients/drive/mac/Resources")
WINDOWS = os.path.join(ROOT, "clients/drive/windows/assets")


def rounded_mask(size: int, radius: float, scale: int = 4) -> Image.Image:
    """A rounded square, drawn large and scaled down for smooth edges."""
    big = Image.new("L", (size * scale, size * scale), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, size * scale - 1, size * scale - 1), radius=radius * scale, fill=255)
    return big.resize((size, size), Image.LANCZOS)


def rounded(tile: Image.Image, radius: float) -> Image.Image:
    out = tile.copy()
    out.putalpha(ImageChops.multiply(out.getchannel("A"), rounded_mask(out.width, radius)))
    return out


def mac_master() -> Image.Image:
    """Apple's macOS icon grid: an 824 tile (~22.5 % corner) on 1024, with its shadow."""
    canvas, size = 1024, 824
    tile = rounded(Image.open(TILE_SRC).convert("RGBA").resize((size, size), Image.LANCZOS), 185.4)
    off = (canvas - size) // 2
    shade = Image.new("RGBA", (size, size), (0, 0, 0, 90))
    shade.putalpha(ImageChops.multiply(shade.getchannel("A"), rounded_mask(size, 185.4)))
    shadow = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    shadow.paste(shade, (off, off + 12), shade)
    out = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    out.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(14)))
    out.alpha_composite(tile, (off, off))
    return out


def menu_glyph() -> Image.Image:
    """The logo's symbol (its first two groups; the third is the wordmark), black, cropped tight."""
    svg = open(LOGO, encoding="utf-8").read()
    groups = re.findall(r"<g>.*?</g>", svg, flags=re.S)[:2]
    body = re.sub(r'fill="[^"]*"', 'fill="#000"', "".join(groups))
    symbol = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="270 140 730 730">{body}</svg>'
    with tempfile.TemporaryDirectory() as d:
        src, out = os.path.join(d, "in.svg"), os.path.join(d, "out.png")
        open(src, "w", encoding="utf-8").write(symbol)
        subprocess.run(["node", PNG, src, out, "1024"], check=True)
        im = Image.open(out).convert("RGBA")
        im.load()
    black = Image.new("RGBA", im.size, (0, 0, 0, 255))
    black.putalpha(im.getchannel("A"))
    return black.crop(black.getchannel("A").getbbox())


def domain_symbol() -> None:
    """OwnWing's symbol as a custom SF Symbol for Finder's sidebar: the File Provider's
    `CFBundleSymbolName`, as Nextcloud and OneDrive do. Finder's sidebar asks for the Small size, so
    the template carries Small, Medium and Large in Regular, and Ultralight and Black at Small, from
    which macOS interpolates every weight (one shape, the same paths in each)."""
    svg = open(LOGO, encoding="utf-8").read()
    groups = re.findall(r"<g>.*?</g>", svg, flags=re.S)[:2]
    paths = re.findall(r'd="([^"]*)"', "".join(groups))
    nums = [float(x) for d in paths for x in re.findall(r"-?\d+(?:\.\d+)?", d)]
    xs, ys = nums[0::2], nums[1::2]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)

    def glyph(left: float, baseline: float, width: float) -> str:
        """The mark `width` wide from `left`, centred on the cap height above `baseline`."""
        k = width / (x1 - x0)
        top = baseline - 35.2 - (y1 - y0) * k / 2

        def move(d: str) -> str:
            out, pair = [], []
            for tok in re.findall(r"[MCLZ]|-?\d+(?:\.\d+)?", d):
                if tok in "MCLZ":
                    out.append(tok)
                    continue
                pair.append(float(tok))
                if len(pair) == 2:
                    out.append(f"{left + (pair[0] - x0) * k:.2f} {top + (pair[1] - y0) * k:.2f}")
                    pair = []
            return " ".join(out)

        return "".join(f'<path d="{move(d)}"/>' for d in paths)

    # the template's rows (baseline, cap line) and a column per weight; Small is 0.8 of Medium, Large 1.29;
    # a little wider than a letter's box, so it reads at the sidebar's size beside iCloud Drive's
    rows = {"S": 696.0, "M": 1126.0, "L": 1556.0}
    width = {"S": 94.0, "M": 118.0, "L": 152.0}
    cols = {"Ultralight": 560.0, "Regular": 1391.0, "Black": 2220.0}
    variants = [("Ultralight", "S"), ("Regular", "S"), ("Black", "S"), ("Regular", "M"), ("Regular", "L")]
    guides = "".join(
        f'<line id="{n}-{z}" style="fill:none;stroke:#27AAE1;opacity:1;stroke-width:0.5;" x1="263" x2="3036" y1="{y}" y2="{y}"/>'
        for z, b in rows.items() for n, y in (("Baseline", b), ("Capline", round(b - 70.459, 3)))
    )
    symbols = ""
    for w, z in variants:
        left, base = cols[w], rows[z]
        right = left + width[z]
        guides += f'<line id="left-margin-{w}-{z}" style="fill:none;stroke:#00AEEF;stroke-width:0.5;opacity:1.0;" x1="{left}" x2="{left}" y1="{base - 95}" y2="{base + 24}"/>'
        guides += f'<line id="right-margin-{w}-{z}" style="fill:none;stroke:#00AEEF;stroke-width:0.5;opacity:1.0;" x1="{right}" x2="{right}" y1="{base - 95}" y2="{base + 24}"/>'
        symbols += f'<g id="{w}-{z}" style="fill-rule:evenodd">{glyph(left, base, width[z])}</g>\n'
    out = (
        '<?xml version="1.0" encoding="UTF-8"?>\n<!--Generator: docs/brand/tools/drive-icons.py-->\n'
        '<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">\n'
        '<svg version="1.1" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="3300" height="2200">\n'
        '<g id="Notes"><text style="stroke:none;fill:black;font-family:sans-serif;font-size:13;" transform="matrix(1 0 0 1 263 322)">Template v.3.0</text></g>\n'
        f'<g id="Guides">{guides}</g>\n<g id="Symbols">\n{symbols}</g>\n</svg>\n'
    )
    folder = os.path.join(MAC, "Symbols.xcassets", "FileProviderDomainSymbol.symbolset")
    os.makedirs(folder, exist_ok=True)
    for name, text in (
        (os.path.join(MAC, "Symbols.xcassets", "Contents.json"), '{\n  "info" : { "author" : "xcode", "version" : 1 }\n}\n'),
        (os.path.join(folder, "Contents.json"), '{\n  "info" : { "author" : "xcode", "version" : 1 },\n  "symbols" : [ { "filename" : "FileProviderDomainSymbol.svg", "idiom" : "universal" } ]\n}\n'),
        (os.path.join(folder, "FileProviderDomainSymbol.svg"), out),
    ):
        open(name, "w", encoding="utf-8").write(text)
        print(os.path.relpath(name, ROOT))


def save(im: Image.Image, path: str, **kw) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path, **kw)
    print(os.path.relpath(path, ROOT))


def main() -> None:
    save(mac_master(), os.path.join(MAC, "AppIcon.icns"), sizes=[(16, 16), (32, 32), (64, 64), (128, 128), (256, 256), (512, 512), (1024, 1024)])
    domain_symbol()
    glyph = menu_glyph()
    for scale, name in ((1, "MenuBar.png"), (2, "MenuBar@2x.png")):
        h = 15 * scale
        save(glyph.resize((round(glyph.width * h / glyph.height), h), Image.LANCZOS), os.path.join(MAC, name), optimize=True)
    # Windows: the tile with Windows 11's gentler corner, every size it draws
    tile = rounded(Image.open(TILE_SRC).convert("RGBA"), 1024 * 0.18)
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    frames = [tile.resize((s, s), Image.LANCZOS) for s in sizes]
    save(frames[-1], os.path.join(WINDOWS, "OwnWing.ico"), format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])


if __name__ == "__main__":
    main()
