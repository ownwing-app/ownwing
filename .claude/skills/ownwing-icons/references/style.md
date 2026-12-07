# The icon language in full

Read when drawing a glyph or judging whether a mark fits the family.

1. **A tile of its own colour.** A rounded square, `rx 28` on a 120 × 120 grid (iOS draws its own
   corners, so the app icon is full bleed). A vertical gradient, lighter at the top, from the app's
   two colours ([colours.md](colours.md)). Never a flat fill, never a border, never a shadow inside.
2. **One bold white glyph.** `#FFFFFF`, soft and rounded: round caps and joins, corner radii
   everywhere, strokes about **9–11 units** (the symbol's own weight). Shapes are simple solids or
   thick outlines a child could trace: a cloud, a folder, a frame, a gauge, a line, a link.
3. **One pale accent.** A single secondary element in the app's pale tint (a sun, a sheet, a coin,
   a needle, the back link, the wing). It adds depth without a second colour. Never more than one
   accent; never a third tone.
4. **Cut-outs, not outlines.** Details are holes through the glyph that show the tile (the
   keyhole, Files' slot), made with `fill-rule="evenodd"`, a mask, or `destinationOut` in SwiftUI.
   Where one shape passes in front of another, cut a gap of about 2.5–4 units around the front one.
5. **The glyph's size.** About 70 % of the tile's width (≈ 84 of 120), optically centred: a heavy
   glyph sits a touch above centre. Nothing closer than 14 units to the tile's edge.
6. **It must read at 16 px.** Check every mark at 180, 60, 29 and 16 px, on light and dark. If the
   16 px version turns to mush, remove detail (the accent first goes smaller, never thinner).
7. **Metaphor: literal and friendly.** What the app is for, drawn plainly (Apple's own icons are
   the bar). No letters or words in a mark, no brand marks of other products, no gradients inside
   the glyph.
