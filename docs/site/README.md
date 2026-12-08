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
| The marks and favicon | `docs/brand/` (`ownwing-icons`), copied by `scripts/brand.mjs` before `dev` and `build` | never edit or commit the copies in `public/`; an app without a mark in `docs/brand/` yet gets a lettered tile in its colours on the home page |
| The repo address, npm, the install command, the releases and the stores' links | `src/lib/site.ts` | also the docs' GitHub links in `src/lib/remark-doc-links.mjs`; an empty store link sends the Downloads card to the platform's guide |
| The home page | `src/pages/index.astro` (the gate (a fresh visit with motion, no `#link`: a dark door with the mark's keyhole, lit from behind on one canvas; the first scroll, tap or key dives through it; the page's inline script shows it before the first paint, `gate()` in the script plays and removes it), hero, the introduction video, the story (each app's plumbing falls into one OwnWing layer), devices, make (with the agent's log), Community apps (`#community`: every home is missing some small app, three steps from an agent's build to `./ownwing ext add`, three cards from the catalog, the Discord channel), folders, then every day and download (`#download`, one card per platform with its mark; the visitor's device is marked), and the dark finale) and its motion, `src/scripts/home.ts` (GSAP, ScrollTrigger, SplitText) | two modes from `gsap.matchMedia`: with motion the moments pin, scrub and snap to their labelled moments (every scene needs a label at its start and its end, or scrolling past it gets stuck) and the still sections rise in; reduced motion stays still; the HTML reads without the script (the story shows its finished layer). Keep the copy short: a line or two per section |
| The platforms' marks (Apple, Android) | `src/lib/icons.ts`, from Simple Icons (CC0) | single-colour, in `currentColor`; used only to say which platform a download is for |
| Community apps (`/apps/`, `/apps/<id>/`, `/apps/publish/`, and a section on the home page) | `src/data/community-apps.json`, the Community apps published index (`https://store.ownwing.app/index.json`, or `OWNWING_COMMUNITY_APPS_URL`), fetched by `scripts/community-apps.mjs` before `dev` and `build`; pages in `src/pages/apps/`, cards in `src/components/AppCard.astro`, helpers in `src/lib/community-apps.ts` | when the index can't be reached the committed snapshot stays (today's has Pomodoro only, built from `extensions/pomodoro`); the home page fills open slots with "Your app here" cards, never made-up apps; a listing's Markdown is escaped before it is rendered; design: `tools/agent/design/community-apps.md` |
| Each community app's presentation (the feature graphic on its card and page, the gallery of captioned screenshots, light or dark with the page, what's new) | the app's own `store/` folder at the commit Community apps lists (`store/listing.json` and its WebP pictures, made with the app by the `ownwing-app-listing` skill), read by `scripts/community-apps.mjs` into `src/data/listings.json` and `public/listings/<id>/` (both git-ignored): an app of this repository from this checkout, any other from its repository's raw files | only the names the format fixes, WebP only, 1.5 MB a picture and 64 kB a listing; an app without one shows its description alone |
| The iPhone's launcher | `src/components/PhoneList.astro`: Apple's inset grouped list, in two groups (OwnWing, then More apps: the extensions), used in the devices and make moments; the rows the script adds copy its markup | the web launcher in the make moment has the same two groups |
| The made-up apps | Recipes, Chores and Notes in `public/demo/`, drawn in the icon family; a visitor's own app gets a coloured tile from its name (`.made-tile`) | the site never names a real extension but Pomodoro |
| The screenshots | `public/shots/<app>-<screen>-<light or dark>.webp` (web 2880×1800, iPhone 585×1266), from the dev servers with fictional data (user `alice`), never a real library | so far OwnWing, Photos and Files (Notes, Calendar, Reminders and Contacts have no shots yet); `public/shots/credits.txt` lists every demo photo's source (CC0) |
| The folders' photos | `public/photos/p01.webp`…, square crops of the same CC0 demo library | `public/photos/sources.txt` maps each to its file in `credits.txt` |
| The coding agents' logos (the finale) | `src/assets/agents/*.svg`, each agent's own mark from LobeHub Icons, all single-colour, inlined so they take the text colour | `src/assets/agents/README.md` says where they come from and whose they are |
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

OwnWing's own tokens (`src/styles/tokens.css`: the apps' greys, OwnWing blue, Geist), light by default;
the top bar's appearance menu (`src/layouts/Base.astro`) switches to dark or to the system's, kept in the browser. The rules it was checked against: real product screenshots over drawn mockups,
every moment a movement of the app tiles, each with a still version for reduced motion and readable without scripts, quiet chrome, a 4 px grid, sentence case, no
invented numbers, quotes or logos, no gradients, glows or eyebrow labels (the launch gate's light is the one exception, on purpose).
