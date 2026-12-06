---
name: ownwing-icons
description: "Draws OwnWing's icons and logos in one family: a gradient app tile, a bold white glyph with one pale accent, cut-outs on a 120-unit grid, each app's colours, shipped as SVG, PNG, web marks and SwiftUI AppMark. Use when drawing or changing any OwnWing mark, app icon, launcher icon, favicon or the iPhone icon, when a new app or extension needs an icon, or when checking that an icon fits the family."
---

# OwnWing icons

One family, built from the owner's drawing of the OwnWing symbol (`docs/brand/ownwing-source.svg`: a
cloud whose arch is a padlock's shackle, a folder with a keyhole, a wing). `docs/brand/README.md` holds
the files and exact numbers; this skill is how to draw a new mark that belongs.

## Make a mark

1. **Pick colours**: the app's row in [references/colours.md](references/colours.md); a new app
   takes a free hue and gets a row there and in `docs/brand/README.md`.
2. **Draw it as SVG** on the 120 grid in `docs/brand/tools/marks.py` (each app is a small function:
   strokes, solids, one accent) and write `docs/brand/<app>-mark.svg` from it. Whole or half units; arcs
   and rounded rects over freehand curves. The rules are below; the detail in
   [references/style.md](references/style.md).
3. **Look at it**: render a board (all marks at 180/60/29/16 px, light and dark) with Playwright
   (`docs/brand/tools/png.cjs`, run with `PW=<a node_modules/playwright>`) and read the PNG. Compare
   with OwnWing's mark: same weight, softness, accent logic.
4. **Ship it to every surface** from the same geometry:
   - the app's web icons: favicon SVG and PNGs, `apple-touch-icon` 180, PWA 192/512 and a maskable
     512 with the glyph at 80 %, and its header logo;
   - OwnWing ID's launcher marks (`apps/auth/web/src/marks.tsx`), or an extension's `icon.svg`
     named in its manifest (`launcher.icon`), which OwnWing ID serves;
   - the iPhone: `AppMark` (`clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/AppMark.swift`) draws the core
     apps with SwiftUI shapes (`Path`, `RoundedRectangle`, `Circle`, `.stroke` with round caps,
     `.blendMode(.destinationOut)` inside a `.compositingGroup()` for cut-outs); an extension's
     module draws its own (`AppMark.Kind`, the ownwing-extension-ios skill). Filled paths convert
     with `docs/brand/tools/svg-to-code.py` (M/L/C/Z, implicit repeats; prints Swift `Path` code and TS
     path strings on the grid).
   - Android: a core module's glyph is `res/drawable/mark_<app>.xml`, written from `marks.py` by
     `python3 clients/android/scripts/icons.py`; `ModuleMark` (`clients/android/app/src/main/java/app/ownwing/ui/Components.kt`) draws it on
     the tile's gradient.
5. **Verify**: the web app's lint and build, `tools/scripts/agent/swift.sh test`, and the simulator
   (`tools/scripts/agent/mac.sh sim --route marks --route hub`, light and `--dark`).

## The rules, in one line each

- A tile of its own colour: rounded square `rx 28` on 120 × 120, vertical gradient lighter at the
  top; never flat, bordered or shadowed (the iOS icon is full bleed: iOS draws the corners).
- One bold white glyph (`#FFFFFF`), round caps and joins, strokes 9–11 units, simple shapes.
- One pale accent in the app's pale tint; never a second accent or a third tone.
- Details are cut-outs (`fill-rule="evenodd"`, a mask, `destinationOut`), gaps of 2.5–4 units.
- The glyph ≈ 84 of 120 wide, optically centred, ≥ 14 units from the edge.
- It must read at 16 px; drop detail before thinning strokes.
- Literal, friendly metaphor; no letters, words, other brands, or gradients inside the glyph.

## Don'ts

- No ink tile with a coloured dot (the 2026-11 family, retired 2026-12-01).
- No outlines in the tile colour to fake gaps (they break on gradients): cut with masks.
- No drop shadows, bevels or glass inside the tile.
- Never redraw the owner's drawing (`docs/brand/ownwing-source.svg`); recolour only.
