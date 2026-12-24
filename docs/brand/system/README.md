# OwnWing design system: the source

Everything that looks like OwnWing starts here. Change the source, generate, look, then commit both.

| File | What it holds |
|---|---|
| `tokens.mjs` | Every value, and the contrast check (`node tokens.mjs`) |
| `assets.mjs`, `styles.mjs`, `flatten.mjs` | The generator: every icon, drawing, colour and shared stylesheet on every system |
| `shell.css`, `moment.css`, `drive-page.html` | The web apps' shared room, the quiet page, OwnWing Drive's page in the browser |
| `kit.css`, `frame.css`, `apps.css.mjs` | The parts, a whole screen's frame, each app's colour |
| `components.mjs` | Each part's preview and guideline |
| `book/` | The brand book |
| `draw.mjs`, `../flock/flock.js` | The master drawings: the logo, the flock, the house, the key |
| `../flock/scenes.js` | The quiet pages: one scene for each message, with the bird doing what it says |
| `community.mjs` | The banner on the community apps repository's page (`node community.mjs <out.png>`) |
| `screens.mjs`, `screens.css` | The approved app previews: what each screen should look like on each system |

- `node assets.mjs` writes everything the products use (`node assets.mjs <id>…`: only an extension's).
- `node build.mjs <out>` writes the design system and its pictures, and draws every part by day and night into `<out>/look`. `python3 index.py <out> <uploads.json>` then writes its index.
- `node canvas.mjs <out>` writes the app previews as artboards. `EXT=<file>` adds an install's own extensions, kept in `local/`.
- `node shots.mjs <out> light|dark [names…]` draws screens and lists what overflows or is too small.
