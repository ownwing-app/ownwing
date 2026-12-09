#!/usr/bin/env python3
"""OwnWing Drive's icons (clients/drive/), from OwnWing's own:

- the app icon: the iPhone's full-bleed tile (clients/ios/OwnWing/Resources/Assets.xcassets/
  AppIcon.appiconset/icon-1024.png), shaped as macOS draws an app icon (an 824-point rounded square
  on a 1024 canvas, a soft shadow under it) for the Mac's `AppIcon.icns`, and as a rounded tile at
  every size Windows asks for in `OwnWing.ico` (the tray, File Explorer's drive, the .exe);
- the menu-bar glyph: the symbol of ownwing-logo.svg (the cloud, the folder with its keyhole, the
  wing) in black on transparent, a template image macOS tints for a light or dark bar, 18 points
  high (`MenuBar.png`, `MenuBar@2x.png`).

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


def save(im: Image.Image, path: str, **kw) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path, **kw)
    print(os.path.relpath(path, ROOT))


def main() -> None:
    save(mac_master(), os.path.join(MAC, "AppIcon.icns"), sizes=[(16, 16), (32, 32), (64, 64), (128, 128), (256, 256), (512, 512), (1024, 1024)])
    glyph = menu_glyph()
    for scale, name in ((1, "MenuBar.png"), (2, "MenuBar@2x.png")):
        h = 18 * scale
        save(glyph.resize((round(glyph.width * h / glyph.height), h), Image.LANCZOS), os.path.join(MAC, name), optimize=True)
    # Windows: the tile with Windows 11's gentler corner, every size it draws
    tile = rounded(Image.open(TILE_SRC).convert("RGBA"), 1024 * 0.18)
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    frames = [tile.resize((s, s), Image.LANCZOS) for s in sizes]
    save(frames[-1], os.path.join(WINDOWS, "OwnWing.ico"), format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])


if __name__ == "__main__":
    main()
