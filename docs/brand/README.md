# OwnWing's marks

The owner's drawing (2026-12-01, `ownwing-source.svg`, kept as drawn): a cloud whose arch is a
padlock's shackle, a folder with a keyhole for the lock's body, and a wing of three feathers
sweeping out of the cloud's base, above the lowercase wordmark "ownwing". Everything else here is
generated from its paths, in OwnWing's Apple-blue identity:

| Colour | Use |
|---|---|
| `#4A94FF` → `#1060F0` (top to bottom) | the tile; the wing in the logo |
| `#FFFFFF` | the cloud on the tile |
| `#CFE2FF` | the wing on the tile |
| `#1D1D1F` | the cloud and the wordmark on light grounds |
| ink `#26272C` → `#121316` | the dark app icon's ground (cloud `#F4F2EE`, wing `#2F7BFF`) |

Files:
- `ownwing-logo.svg`, `ownwing-logo-dark.svg`: the full logo (symbol above the wordmark) for light
  and dark grounds.
- `ownwing-mark.svg`: the symbol on its rounded tile (web, favicons; OwnWing ID's
  `apps/auth/web/public/favicon.svg` is the same).
- `ownwing-icon.svg` (light), `ownwing-icon-dark.svg`, `ownwing-icon-tinted.svg`: the iPhone app icon,
  full bleed.
- The symbol sits on the 120-unit grid 84 wide, centred. SwiftUI draws it natively (`OwnWingMark`,
  `clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingMark.swift`) and the web in
  `apps/auth/web/src/marks.tsx` (`kind: "home"`), both generated from the source's paths.

Regenerate the PNGs with Playwright after a change: the app icon's three 1024s with `png.cjs`, and
OwnWing ID's web icons (`favicon.svg`, 64 px `favicon.png`, `icon-192/512.png`, the maskable 512 with
the glyph at 80 %, the 180 px `apple-touch-icon.png` from the full-bleed `ownwing-icon.svg`) with
`PW=<a node_modules/playwright> python3 docs/brand/tools/web-icons.py auth`. Never hand-edit them.

## The family (2026-12-01)

Every app has a mark in OwnWing's own language: a tile of its own colour (a vertical gradient,
lighter at the top, `rx 28` on the 120 grid), one bold white glyph, one accent in the app's pale
tint, details cut out rather than outlined. How to draw one, the rules and the sizes to check: the
`ownwing-icons` skill (`.claude/skills/ownwing-icons/SKILL.md`). It replaced the 2026-11 family (an
ink tile, an off-white line, one coloured dot).

| Mark | Tile, top → bottom | Pale accent | Glyph |
|---|---|---|---|
| `photos-mark.svg` | `#FFD54A` → `#FF9F0A` | `#FFF1C4`, the sun | two hills in a rounded frame |
| `files-mark.svg` | `#8A93FF` → `#4B57F0` | `#DADDFF`, the sheet | OwnWing's folder, a slot cut through |
| `notes-mark.svg` | `#FFA05C` → `#F2711C` | `#FFE2CC`, the binding | a page with three lines cut through |
| `calendar-mark.svg` | `#FF7A6B` → `#E5383B` | `#FFDAD5`, the header | a page on two rings, its days and today (a circle) cut through |
| `reminders-mark.svg` | `#4FD8C4` → `#0FA394` | `#CDF5EF`, the ticked circle | a checklist: a ticked circle, two open ones, three bars |
| `contacts-mark.svg` | `#A6B4CA` → `#5A6A84` | `#E2E8F1`, the index tabs | an address book's card, a person cut through |
| (no file: the iPhone's `.plain`, OwnWing ID's `app.svg`) | `#8E8E93` → `#636366` | `#E5E5EA` | a rounded square; four squares |

Each extension's mark is its own: `extensions/<folder>/.agents/brand/mark.py` draws it in the
same terms (`MARK`: name, tile colours, pale accent, glyph; the file it writes; optionally the web
icons it needs), and `marks.py` finds it; its colours and glyph are listed there, not here (it
writes, for example, `.agents/brand/mark.svg`). An
extension without one keeps its launcher icon as the drawing itself: Pomodoro, the example extension, draws a
round timer with its crown on `#FF7AB4` → `#E23A7E`, the time left in the pale `#FFD6E8` (launcher colour
`#EE5596`), in `extensions/pomodoro/icon.svg`.

Header logos draw the glyph bare: no tile, the glyph in the text colour, the accent at half
strength.

Tools (`tools/`):
- `marks.py` draws them all. `python3 docs/brand/tools/marks.py` writes the files above and each
  extension's mark; `python3 docs/brand/tools/marks.py <app> <tile|bleed|maskable|glyph>` prints one
  variant (an extension's by its manifest id).
- `web-icons.py` writes the web apps' icons from it (`PW=<a node_modules/playwright>`): Photos' and
  Files' and Notes' `public/icons/` (`icon.svg`, 192, 512, the maskable 512 with the glyph at 80 %,
  the full-bleed 180 touch icon), Calendar's (with Reminders') and Contacts' `public/<app>.svg` and
  `public/<app>-touch.png`, OwnWing ID's own web icons (`apps/auth/web/public/`, from `ownwing-mark.svg` and `ownwing-icon.svg`) and launcher icons (`apps/auth/web/public/icons/`), and each
  extension's that asks for them (`web_icons(k)` in its `mark.py`, given these tools: a tile, a
  glyph, a PNG, a PNG-in-ICO favicon).
- `png.cjs` renders one SVG to a PNG with Playwright; `svg-to-code.py` turns filled paths into
  Swift `Path` code and TS path strings.

The same geometry is drawn in code where a mark must follow the page: each web app's header
(`apps/<app>/web/src/shell.tsx`, an extension's own), Notes' server-rendered pages
(`apps/notes/server/src/page.rs`), OwnWing ID's launcher (`apps/auth/web/src/marks.tsx`), the iPhone
(`AppMark` in `clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/AppMark.swift`; an extension's in its own
module) and Android (`ModuleMark` in `clients/android/app/src/main/java/app/ownwing/ui/Components.kt`, its
glyphs `res/drawable/mark_<app>.xml` written by `clients/android/scripts/icons.py` from `marks.py`). Change a
mark in `marks.py` (an extension's in its `mark.py`, which names its own) and in each of those.
