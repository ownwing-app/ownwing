#!/usr/bin/env python3
"""Writes OwnWing's mark and logo as inline SVG for the stage (compositions/stage.html), from docs/brand/'s own paths, split
into the parts the film animates: the tile, the cloud and lock (one path, its keyhole a hole; an outline copy traces it
before it fills), and the wing's three feathers
(the top feather is its own path; the lower two share one path and are separated by two clip polygons along the gap
between them). Run: python3 tools/marks_inline.py <prefix> mark|logo  → prints the <svg>.
Pivot of the wing (in the paths' coordinates): 683 686, the root where it leaves the cloud."""
import re, sys, pathlib
root = pathlib.Path(__file__).resolve().parents[1]
prefix, kind = sys.argv[1], sys.argv[2]
src = (root / "assets" / ("marks/ownwing.svg" if kind == "mark" else "brand/logo.svg")).read_text()
paths = re.findall(r'<path[^>]*?d="([^"]+)"', src)
cloud = paths[0]
subs = re.findall(r"M[^M]+", cloud)
wing1, wing2 = paths[1], paths[2]
letters = paths[3:] if kind == "logo" else []
clipA = "500,0 1200,0 1200,524 500,779"; clipB = "500,779 1200,524 1200,1100 500,1100"
ink = "#FFFFFF" if kind == "mark" else "#1D1D1F"
wf = "#CFE2FF" if kind == "mark" else f"url(#{prefix}-wg)"
g = 'transform="translate(-15.839 -4.161) scale(0.11983)"' if kind == "mark" else ""
vb = "0 0 120 120" if kind == "mark" else "130 279 994 747"
feather = lambda n, d, clip="": (f'<g id="{prefix}-f{n}"><path fill-rule="evenodd" fill="{wf}" d="{d}"{clip}/>'
                                 f'<path class="{prefix}-hl" fill-rule="evenodd" fill="#FFFFFF" opacity="0" d="{d}"{clip}/></g>')
out = [f'<svg id="{prefix}" class="anim-mark" viewBox="{vb}" xmlns="http://www.w3.org/2000/svg">',
       f'<defs><linearGradient id="{prefix}-bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4A94FF"/><stop offset="1" stop-color="#1060F0"/></linearGradient>'
       f'<linearGradient id="{prefix}-wg" x1="0" y1="0" x2="0" y2="1" gradientUnits="objectBoundingBox"><stop offset="0" stop-color="#4A94FF"/><stop offset="1" stop-color="#1060F0"/></linearGradient>'
       f'<clipPath id="{prefix}-cA" clipPathUnits="userSpaceOnUse"><polygon points="{clipA}"/></clipPath><clipPath id="{prefix}-cB" clipPathUnits="userSpaceOnUse"><polygon points="{clipB}"/></clipPath></defs>']
if kind == "mark": out.append(f'<rect id="{prefix}-tile" width="120" height="120" rx="28" fill="url(#{prefix}-bg)"/>')
out.append(f'<g {g}>')
out.append(f'<path id="{prefix}-line" fill="none" stroke="{ink}" stroke-width="16" stroke-linejoin="round" pathLength="1" stroke-dasharray="1 1" stroke-dashoffset="1" d="{cloud}"/>')
out.append(f'<path id="{prefix}-cloud" fill-rule="evenodd" fill="{ink}" opacity="0" d="{cloud}"/>')
out.append(feather(3, wing2, f' clip-path="url(#{prefix}-cB)"'))
out.append(feather(2, wing2, f' clip-path="url(#{prefix}-cA)"'))
out.append(feather(1, wing1))
for i, d in enumerate(letters): out.append(f'<path class="{prefix}-l" fill-rule="evenodd" fill="{ink}" d="{d}"/>')
out.append("</g></svg>")
print("".join(out))
