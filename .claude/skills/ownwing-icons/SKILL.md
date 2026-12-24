---
name: ownwing-icons
description: "Draws OwnWing's logos and icons in one family: an app's logo is a flat tile of its own colour with one flat symbol and no outline (white first, one part gold), the OwnWing logo stands free, all from one master drawing that a generator writes to every system (web icons, favicons, iPhone, Android, Mac, Windows, extensions). Use when drawing or changing any OwnWing mark, app icon, launcher icon, favicon or home-screen icon, when a new app or extension needs an icon, or when checking that an icon fits the family."
---

# OwnWing icons

Every logo has **one master drawing** in `docs/brand/system/draw.mjs` (the birds and the house in
`docs/brand/flock/flock.js`), and one command writes it everywhere:

```sh
node docs/brand/system/assets.mjs            # everything
node docs/brand/system/assets.mjs <id>…      # only an extension's
```

(`npm ci` in `apps/files/web` first; Chromium, or `CHROME=<path>`.) What it writes, and the rules of the logo and the
app logos: `docs/brand/README.md` and the brand book's `docs/brand/system/book/2-logo.md`. Never edit an output.

## Make an app's logo

1. **The colour**: from the reserved ones ([references/colours.md](references/colours.md)). It goes in
   `docs/brand/system/tokens.mjs` (a core app) or the extension's `mark.mjs`.
2. **The symbol**: a thing people know, seen flat from the front, in the flock's flat shapes ([references/style.md](references/style.md)).
   - A core app: a `symbol` in `draw.mjs`.
   - An extension: `extensions/<folder>/.agents/brand/mark.mjs`, which exports `color`, `symbol(F)` (the drawing, in the same
     coordinates, with the parts of `F`), `icons` (the files it needs: `{'icon.svg': 'tile', …}`) and, for a compiled
     iPhone module, `swift` (where its drawing goes). `./ownwing ext new` writes a first one.
3. **Look at it** at 180, 46, 28 and 16 px, light and dark, beside the others.
4. **Generate**, then check the surfaces it appears on: the web header, Home's app library on the
   web, the iPhone and Android, the home-screen icons.

## The rules, in one line each

- A logo is a square tile of the app's colour, corners 30 of 120, no line around it; never a puzzle piece,
  a gradient, a shadow or a circle. Where a phone cuts the corners, the colour fills the square.
- One symbol, about 72 of 120 wide, in the middle, at least 20 from every edge: nothing of it ever leaves the tile.
- White first, gold for the one thing that matters, then blue and pale blue; dark blue (`F.k2`) for small
  lines only. Nothing has an outline: two shapes that touch differ in colour.
- It reads at 16 px: take parts away before making them thinner.
- No letters, words, faces or other brands.
- **The OwnWing logo is a bird that is a house** (`logo()` in `draw.mjs`): its back is the roof, its door is open. Blue with a
  gold beak, flat; white on a blue ground. Circles and one straight line: never redraw it freehand.
- **It stands free**, without a tile, a circle or a box. Only a home-screen icon (a phone's, the Mac's)
  has the blue ground.
- In a picture of the house an app is a lit window: the same symbol on the same colour. Nowhere else, Home included.
