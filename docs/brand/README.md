# OwnWing's brand

The house, the key, the flock and the paint. **The brand book is [system/book/](system/book/README.md)**: what OwnWing is,
how it speaks, looks and moves, and how to add to it.

| Folder, file | What it is |
|---|---|
| `system/` | The design system's source: every value (`tokens.mjs`), the logos (`draw.mjs`), the web apps' shared stylesheet (`shell.css`), the quiet page (`moment.css`), and the generator (`assets.mjs`). Its [README](system/README.md) |
| `flock/` | The birds, the house, the keys and the pieces (`flock.js`), who the birds are (`personas.md`), a page that shows them all (`index.html`) |
| `ownwing-source.svg` | The owner's first drawing (2026-12-01), kept as drawn: the elements every version keeps |
| `ownwing-logo.svg`, `-dark.svg` | The logo with its name, for light and dark grounds |
| `ownwing-mark.svg` | The logo alone, standing free: the one to use |
| `ownwing-mark-ink.svg`, `-white.svg` | One colour, for printing or engraving |
| `ownwing-icon.svg` | On blue to the edge: only for a home-screen icon |
| `<app>-mark.svg` | Each app's logo |

All the `.svg` files but the source are generated: `node docs/brand/system/assets.mjs` writes them and every icon, favicon,
drawing and colour file the products use (the web apps' `public/`, their servers' quiet pages, the iPhone's
`Drawings.swift` and app icon, Android's vector drawables and launcher icon, OwnWing Drive's icons and page, the extensions'
icons from their `.agents/brand/mark.mjs`). Change a drawing or a value, run it, look, commit both.

To draw a new logo: the `ownwing-icons` skill (`.claude/skills/ownwing-icons/SKILL.md`). To style a screen: `ownwing-design`.
