# ownwing.app

The landing page and the documentation, in Astro. Static: `npm run build` writes `dist/`.

```bash
cd docs/site
npm ci
npm run dev        # http://localhost:4321
npm run build      # dist/, what ownwing.app serves
```

## Where things come from

| What | Source | Gotcha |
|---|---|---|
| The docs (`/docs/<slug>/`) | the repo's `docs/*.md`, rendered as they are (`src/content.config.ts`) | links between docs (`install.md#ports`) become `/docs/install/#ports`, links into the repo open on GitHub (`src/lib/remark-doc-links.mjs`); the sidebar's order is `DOCS` in `src/lib/site.ts`, so a new doc gets a row there |
| The logos, the birds, the drawing code | `docs/brand/` (`ownwing-icons`), copied by `scripts/brand.mjs` before `dev` and `build` | never edit or commit the copies (`public/favicon.svg`, `public/marks/`, `public/flock/`, `src/scripts/flock.js`) |
| The colours, fonts and radii | `src/styles/tokens.css`, written by `docs/brand/system/assets.mjs` | never edited here |
| The repo address, npm, the install command, the releases | `src/lib/site.ts` | also the docs' GitHub links in `src/lib/remark-doc-links.mjs` |
| The home page | the words `src/pages/index.astro`, the look `src/styles/home.css`, the scenes `src/scripts/scenes.js` (they only place the flock's drawings), the movement `src/scripts/home.js` (GSAP), each section's flat colour `src/scripts/paint.js` | twelve sections, each one screen, one bird, one idea; one scroll (a push of the wheel, a flick, an arrow key) is one action: the next step of the section (`data-steps`) or the next section; on a phone the page is scrolled by the finger itself and the browser's scroll snap stops it (no touch handler moves it: `home.css` `.stop`); a short window or reduced motion scrolls normally; the first screen and its own section say to keep OwnWing off the internet for now; with reduced motion every scene is its finished picture; the words read without scripts; always by day |
| Every other page | a room (`.room`, `.head`, `.sheet` in `src/styles/site.css`): the title on the paint, the content on the sheet; a community app's page takes the app's colour (`roomOf` in `src/lib/community-apps.ts`) | light, dark or the system's, chosen at the foot of the page and kept in the browser |
| Community apps (`/apps/`, `/apps/<id>/`, `/apps/publish/`) | `src/data/community-apps.json`, the Community apps published index (`https://store.ownwing.app/index.json`, or `OWNWING_COMMUNITY_APPS_URL`), fetched by `scripts/community-apps.mjs` before `dev` and `build`; pages in `src/pages/apps/`, cards in `src/components/AppCard.astro`, helpers in `src/lib/community-apps.ts` | when the index can't be reached the committed snapshot stays (today's has Pomodoro only, built from `extensions/pomodoro`); the list ends with one open slot, never made-up apps; a listing's Markdown is escaped before it is rendered; design: `tools/agent/design/community-apps.md` |
| Each community app's presentation (the feature graphic as the page's link preview, the gallery of captioned screenshots, light or dark with the page, what's new) | the app's own `store/` folder at the commit Community apps lists (`store/listing.json` and its WebP pictures, made with the app by the `ownwing-app-listing` skill), read by `scripts/community-apps.mjs` into `src/data/listings.json` and `public/listings/<id>/` (both git-ignored): an app of this repository from this checkout, any other from its repository's raw files | only the names the format fixes, WebP only, 1.5 MB a picture and 64 kB a listing; an app without one shows its description alone |
| The screenshots | `public/shots/photos-web.webp`, `photos-iphone.webp`, from the dev servers with fictional data (user `alice`), never a real library | `public/shots/credits.txt` lists every demo photo's source (CC0) |
| The folders' photos | `public/photos/p01.webp`…, square crops of the same CC0 demo library | `public/photos/sources.txt` maps each to its file in `credits.txt` |
| The link preview | `public/og.png`, a photograph of `/og/` at 1200×630 | re-take it after changing the headline |

## Hosting

Cloudflare Pages, connected to this repository (project `ownwing`): every push to `main` builds and
deploys it, and each pull request gets a preview address. Its build settings, set once in the
Cloudflare dashboard:

| Setting | Value |
|---|---|
| Root directory | `docs/site` |
| Build command | `npm ci && npm run build` |
| Output directory | `dist` |
| Environment variable | `NODE_VERSION` = `22` |

The domain `ownwing.app` uses Cloudflare's nameservers, and the project's Custom domains list
`ownwing.app` and `www.ownwing.app` (Cloudflare makes their DNS records and certificates).

## Design

The design system in `docs/brand/system/` (the `ownwing-design` skill): flat paint that never moves, birds, windows and words that
do, plain sheets, Gabarito for titles and Geist for reading. No gradients, glows, invented numbers, quotes or logos.
