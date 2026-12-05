#!/usr/bin/env python3
"""One board per example: web | iPhone | Android, light and dark, side by side (phone width).
Inputs: packages/sdk/react/shots (node e2e/shots.mjs), the iPhone's simulator shots (tools/scripts/agent/mac.sh sim
--route ui/<name> [--dark]; pass their folder as --ios, files <name>[-dark].png), Android's Paparazzi
images (tools/scripts/agent/android.sh recordPaparazziDebug). Output: packages/contracts/ui/compare/<name>-<theme>.png."""
import argparse, glob, os
from PIL import Image, ImageDraw

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..", ".."))
NAMES = {"tasks": "tasks", "task": "task", "task-new": "taskNew", "settings": "settings",
         "overview": "overview", "planner-month": "plannerMonth", "planner-week": "plannerWeek"}
ap = argparse.ArgumentParser()
ap.add_argument("--ios", default=os.path.expanduser("~/.cache/ownwing-agent/shots"))
a = ap.parse_args()
H = 1500
def fit(path):
    if not path or not os.path.exists(path):
        return Image.new("RGB", (400, 300), (200, 60, 60))
    im = Image.open(path).convert("RGB")
    w = round(im.width * H / im.height)
    return im.resize((w, H), Image.LANCZOS)
for name, k in NAMES.items():
    for theme in ("light", "dark"):
        web = os.path.join(ROOT, "packages/sdk/react/shots", f"{name}-{theme}-390.png")
        ios = os.path.join(a.ios, f"ui-{name}{'-dark' if theme == 'dark' else ''}.png")
        if not os.path.exists(ios):
            cand = glob.glob(os.path.join(a.ios, f"*{name}*{'dark' if theme == 'dark' else ''}*.png"))
            cand = [c for c in cand if (theme == "dark") == ("dark" in os.path.basename(c))]
            ios = cand[0] if cand else None
        T = theme.capitalize()
        an = os.path.join(ROOT, f"clients/android/app/src/test/snapshots/images/app.ownwing.adaptive_{T}ShotsTest_{k}_{name.replace('-', '_')}.png")
        ims = [fit(web), fit(ios), fit(an)]
        gap, top = 24, 40
        board = Image.new("RGB", (sum(i.width for i in ims) + gap * 4, H + top + gap), (128, 128, 128))
        d = ImageDraw.Draw(board)
        x = gap
        for label, im in zip(("web", "iPhone", "Android"), ims):
            d.text((x, 12), label, fill=(255, 255, 255))
            board.paste(im, (x, top)); x += im.width + gap
        board.save(os.path.join(ROOT, "packages/contracts/ui/compare", f"{name}-{theme}.png"))
