#!/usr/bin/env python3
"""The Mac app's icon (decision 0018), from the iPhone's: the same full-bleed tile, shaped the way macOS
draws an app icon (an 824-point rounded square on a 1024 canvas, a soft shadow under it), at every size
the asset catalog asks for.

    python3 docs/brand/tools/mac-icon.py

Reads clients/ios/OwnWing/Resources/Assets.xcassets/AppIcon.appiconset/icon-1024.png and writes
clients/ios/Mac/Assets.xcassets/AppIcon.appiconset (PNGs and Contents.json). Needs Pillow. Run it again
after the iPhone's icon changes; never edit its output by hand.
"""
import json
import os

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
SRC = os.path.join(ROOT, "clients/ios/OwnWing/Resources/Assets.xcassets/AppIcon.appiconset/icon-1024.png")
OUT = os.path.join(ROOT, "clients/ios/Mac/Assets.xcassets/AppIcon.appiconset")

CANVAS, TILE = 1024, 824
RADIUS = 185.4  # Apple's macOS icon grid: 824 tile, ~22.5 % corner


def rounded_mask(size: int, radius: float, scale: int = 4) -> Image.Image:
    """A rounded square, drawn large and scaled down for smooth edges."""
    big = Image.new("L", (size * scale, size * scale), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, size * scale - 1, size * scale - 1), radius=radius * scale, fill=255)
    return big.resize((size, size), Image.LANCZOS)


def master() -> Image.Image:
    tile = Image.open(SRC).convert("RGBA").resize((TILE, TILE), Image.LANCZOS)
    mask = rounded_mask(TILE, RADIUS)
    tile.putalpha(ImageChops.multiply(tile.getchannel("A"), mask))
    off = (CANVAS - TILE) // 2
    # the shadow macOS icons carry: soft, a little below the tile
    shadow = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    shade = Image.new("RGBA", (TILE, TILE), (0, 0, 0, 90))
    shade.putalpha(ImageChops.multiply(shade.getchannel("A"), mask))
    shadow.paste(shade, (off, off + 12), shade)
    shadow = shadow.filter(ImageFilter.GaussianBlur(14))
    out = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    out.alpha_composite(shadow)
    out.alpha_composite(tile, (off, off))
    return out


def main() -> None:
    os.makedirs(OUT, exist_ok=True)
    big = master()
    images = []
    for points in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            px = points * scale
            name = f"icon-{points}@{scale}x.png"
            big.resize((px, px), Image.LANCZOS).save(os.path.join(OUT, name), optimize=True)
            images.append({"filename": name, "idiom": "mac", "scale": f"{scale}x", "size": f"{points}x{points}"})
    with open(os.path.join(OUT, "Contents.json"), "w", encoding="utf-8") as f:
        json.dump({"images": images, "info": {"author": "xcode", "version": 1}}, f, indent=2)
        f.write("\n")
    print(f"wrote {len(images)} icons to {os.path.relpath(OUT, ROOT)}")


if __name__ == "__main__":
    main()
