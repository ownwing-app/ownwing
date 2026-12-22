#!/usr/bin/env python3
"""An extension's listing (extensions/<id>/store/listing.json and its pictures): check it, or print its digest.

  listing.py check <extension folder> [--warn] [--words]   problems on stderr, exit 1 (--warn: print them as
                                                  warnings, exit 0; --words: only the words and shots, not the pictures)
  listing.py digest <extension folder>           the digest of what the pictures are made from
  listing.py categories                          the Community apps categories, one per line

The format is in tools/agent/design/community-apps.md § The listing; the skill that makes it is ownwing-app-listing.
A listing is stale when what its pictures are drawn from changed since they were made: the manifest, the icon,
the listing's own words and shots, and its `sources` (the files that make the screens and their demo data)."""
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

CATEGORIES = ["home", "family", "money", "food", "health", "media", "productivity", "education", "utilities", "developer", "other"]
PLATFORMS = ["web", "iphone", "android"]
THEMES = ["light", "dark"]
# what the composer writes: (width, height) per kind of picture
SIZES = {"feature": (1024, 500), "web": (1920, 1200), "iphone": (1080, 1920), "android": (1080, 1920)}
MAX_BYTES = 1_500_000
SKIP_DIRS = {"locales", "test", "tests", "node_modules", "dist", ".build"}


def load(ext):
    f = ext / "store" / "listing.json"
    if not f.is_file():
        return None, f
    return json.loads(f.read_text(encoding="utf-8")), f


def manifest(ext):
    return json.loads((ext / "ownwing-extension.json").read_text(encoding="utf-8"))


def source_files(ext, listing):
    out = []
    for s in listing.get("sources") or ["src"]:
        p = (ext / s).resolve()
        if not str(p).startswith(str(ext.resolve())):
            continue
        if p.is_file():
            out.append(p)
        elif p.is_dir():
            for f in sorted(p.rglob("*")):
                rel = f.relative_to(ext)
                if f.is_file() and not (SKIP_DIRS & set(rel.parts[:-1])) and ".test." not in f.name:
                    out.append(f)
    return out


def digest(ext, listing):
    """sha256 over the manifest, the icon, the listing without its `generated` block, and its sources."""
    m = manifest(ext)
    m.pop("languages", None)  # the pictures are in English: another language doesn't change them
    h = hashlib.sha256()
    words = {k: v for k, v in listing.items() if k != "generated"}
    h.update(b"listing\0" + json.dumps(words, sort_keys=True, ensure_ascii=False).encode() + b"\0")
    # the manifest as data (its formatting doesn't count), then the files' bytes
    h.update(b"manifest\0" + json.dumps(m, sort_keys=True, ensure_ascii=False).encode() + b"\0")
    files = [ext / m.get("launcher", {}).get("icon", "icon.svg")] + source_files(ext, listing)
    for f in sorted(set(files)):
        if f.is_file():
            h.update(str(f.relative_to(ext)).encode() + b"\0" + hashlib.sha256(f.read_bytes()).digest())
    return h.hexdigest()


def webp_size(b):
    """(width, height) of a WebP file, or None."""
    if len(b) < 30 or b[:4] != b"RIFF" or b[8:12] != b"WEBP":
        return None
    kind = b[12:16]
    if kind == b"VP8X":
        return 1 + int.from_bytes(b[24:27], "little"), 1 + int.from_bytes(b[27:30], "little")
    if kind == b"VP8 " and b[23:26] == b"\x9d\x01\x2a":
        w, h = struct.unpack("<HH", b[26:30])
        return w & 0x3FFF, h & 0x3FFF
    if kind == b"VP8L" and b[20] == 0x2F:
        bits = int.from_bytes(b[21:25], "little")
        return (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
    return None


def text(problems, listing, key, limit, required=True, one_line=False):
    v = listing.get(key)
    if v is None and not required:
        return
    if not isinstance(v, str) or not v.strip():
        problems.append(f"{key}: missing (text)")
    elif len(v) > limit:
        problems.append(f"{key}: {len(v)} characters, at most {limit}")
    elif one_line and "\n" in v.strip():
        problems.append(f"{key}: one line")


def check(ext, words_only=False):
    problems = []
    listing, f = load(ext)
    if listing is None:
        return [f"no listing ({f.relative_to(ext.parent.parent) if ext.parent.parent in f.parents else f}): make it with the ownwing-app-listing skill"]
    m = manifest(ext)
    text(problems, listing, "summary", 80, one_line=True)
    text(problems, listing, "description", 2000)
    text(problems, listing, "whatsNew", 500)
    if listing.get("version") != m.get("version"):
        problems.append(f"whatsNew is for version {listing.get('version')!r}, the app is {m.get('version')!r}: say what's new in it")
    cats = listing.get("categories")
    if not isinstance(cats, list) or not 1 <= len(cats) <= 3 or any(c not in CATEGORIES for c in cats) or len(set(cats)) != len(cats):
        problems.append(f"categories: 1 to 3 of {', '.join(CATEGORIES)}")
    feat = listing.get("feature")
    if not isinstance(feat, dict) or not isinstance(feat.get("headline"), str) or not 1 <= len(feat["headline"]) <= 48:
        problems.append("feature.headline: the feature graphic's line, at most 48 characters")
    shots = listing.get("screenshots")
    if not isinstance(shots, list) or not 4 <= len(shots) <= 8:
        problems.append("screenshots: 4 to 8 pictures")
        shots = []
    for i, s in enumerate(shots, 1):
        if not isinstance(s, dict):
            problems.append(f"screenshots[{i}]: an object")
            continue
        if s.get("platform") not in PLATFORMS:
            problems.append(f"screenshots[{i}].platform: one of {', '.join(PLATFORMS)}")
        if not isinstance(s.get("screen"), str) or not s["screen"].startswith("/"):
            problems.append(f"screenshots[{i}].screen: the screen's address on the extension (/api/ui/…)")
        if not isinstance(s.get("headline"), str) or not 1 <= len(s["headline"]) <= 40:
            problems.append(f"screenshots[{i}].headline: at most 40 characters")
        if "caption" in s and (not isinstance(s["caption"], str) or len(s["caption"]) > 90):
            problems.append(f"screenshots[{i}].caption: at most 90 characters")
    if m.get("ui", {}).get("entry"):
        missing = [p for p in PLATFORMS if p not in {s.get("platform") for s in shots if isinstance(s, dict)}]
        if missing:
            problems.append(f"screenshots: its screens are drawn on the web, iPhone and Android; none shows {', '.join(missing)}")
    if problems or words_only:
        return problems

    gen = listing.get("generated")
    if not isinstance(gen, dict):
        return ["the pictures aren't made yet: run tools/scripts/app-listing/make.sh (the ownwing-app-listing skill)"]
    want = {"feature": [(f"feature-{t}.webp", SIZES["feature"]) for t in THEMES]}
    for i, s in enumerate(shots, 1):
        want[f"screenshots[{i}]"] = [(f"shot-{i}-{t}.webp", SIZES[s["platform"]]) for t in THEMES]
    for what, files in want.items():
        for name, size in files:
            p = ext / "store" / name
            if not p.is_file():
                problems.append(f"{what}: store/{name} is missing")
                continue
            b = p.read_bytes()
            got = webp_size(b)
            if got != size:
                problems.append(f"store/{name}: {'not a WebP picture' if got is None else f'{got[0]}×{got[1]}'}, expected {size[0]}×{size[1]}")
            if len(b) > MAX_BYTES:
                problems.append(f"store/{name}: {len(b) // 1000} kB, at most {MAX_BYTES // 1000}")
    extra = sorted(p.name for p in (ext / "store").glob("*.webp") if p.name not in {n for fs in want.values() for n, _ in fs})
    if extra:
        problems.append(f"store/ has pictures no listing names: {', '.join(extra)}")
    if gen.get("digest") != digest(ext, listing):
        problems.append("stale: the screens, the icon, the manifest or the listing changed since its pictures were made; make them again (tools/scripts/app-listing/make.sh)")
    return problems


def main(argv):
    if len(argv) >= 1 and argv[0] == "categories":
        print("\n".join(CATEGORIES))
        return 0
    if len(argv) < 2 or argv[0] not in ("check", "digest"):
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    ext = Path(argv[1]).resolve()
    if not (ext / "ownwing-extension.json").is_file():
        print(f"{argv[1]}: no ownwing-extension.json", file=sys.stderr)
        return 2
    if argv[0] == "digest":
        listing, f = load(ext)
        if listing is None:
            print(f"{f}: missing", file=sys.stderr)
            return 1
        print(digest(ext, listing))
        return 0
    try:
        problems = check(ext, words_only="--words" in argv)
    except (ValueError, OSError) as e:
        problems = [f"store/listing.json: {e}"]
    name = re.sub(r"^.*/extensions/", "extensions/", str(ext))
    for p in problems:
        print(f"{'warning: ' if '--warn' in argv else ''}{name}: {p}", file=sys.stderr)
    if not problems:
        print(f"{name}: the listing's words and shots are valid" if "--words" in argv else f"{name}: the listing is complete and current")
    return 1 if problems and "--warn" not in argv else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
