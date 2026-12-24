---
name: ownwing-app-listing
description: "Makes an OwnWing extension's Community apps presentation the way Google Play and the App Store show apps, as part of making or finishing the app: the short and long description, what's new, the category, a feature graphic and 4–8 captioned screenshots of its real screens on the web, iPhone and Android in device frames on the brand's plain ground, light and dark, in extensions/<id>/store/ (listing.json and WebP pictures), drawn from the app's own answers on its demo data with no server (the web preview's record and replay, the iPhone simulator's listing/<n> route, Android's Paparazzi), composed in HTML and CSS by Playwright, then checked (listing.py: present, valid, current). Use whenever an extension is made, changed or finished, when someone asks for a store listing, screenshots, a feature graphic, a presentation or a preview of an app for Community apps or ownwing.app, before ./ownwing ext publish, or when the listing check says missing or stale."
---

# An app's listing

Every extension carries its presentation in its own folder, beside its code, so Community apps shows it at the
exact commit it lists (`tools/agent/design/community-apps.md` § The listing):

```
extensions/<id>/store/listing.json          the words and the shots (you write them), `generated` (the composer writes it)
extensions/<id>/store/feature-<light|dark>.webp      the feature graphic, 1024 × 500
extensions/<id>/store/shot-<n>-<light|dark>.webp     the screenshots: phone 1080 × 1920, web 1920 × 1200
```

It is part of making the app, not a chore after it: **an app is finished when its listing is current**. Make
it when the app is first built, and again whenever its screens, icon, manifest, demo data or words change (the
check says "stale"). The person asks for the app; the listing comes with it, unasked.

## 1. Write the words and choose the shots

`store/listing.json` (English; Community apps is in English):

```json
{
  "summary": "One line, at most 80 characters: what it is for",
  "description": "Markdown, a few short paragraphs, at most 2000: what it does, then that it signs in with OwnWing, keeps its data on your machine and draws natively on the web, iPhone and Android",
  "whatsNew": "What this version brings, at most 500 (the first: what it does)",
  "version": "0.1.0",
  "categories": ["productivity"],
  "feature": { "headline": "The feature graphic's line, at most 48" },
  "screenshots": [
    { "platform": "iphone", "screen": "/api/ui/home", "headline": "At most 40 characters", "caption": "At most 90, optional" }
  ],
  "sources": ["src/screens.ts", "scripts/demo-data.mjs"],
  "record": { "start": "node dist/server.js", "demo": "node scripts/demo-data.mjs \"$OWNWING_STORE_USERS\" preview" }
}
```

- **4 to 8 screenshots, each on one platform**, the three platforms mixed (an adaptive app's screens are drawn on all
  three: each must appear). `screen` is any address the app answers (`/api/ui/home?tab=stats` opens a tab). Order them
  like a store page: the screen that says what the app is first, then the work it does, then the details.
- **Headlines sell the moment, not the feature list**: a verb and a benefit, sentence case, no full stop ("Watch your
  streak grow", not "Statistics screen"). Captions add one concrete fact. OwnWing's voice: plain, calm, no
  exclamation marks, no invented numbers or quotes.
- `version` is the manifest's: a new version needs new `whatsNew`, or the check fails.
- `categories`: 1 to 3 of `python3 tools/scripts/app-listing/listing.py categories`.
- `sources`: the files the screens and their demo data come from (default `src`, without locales and tests); a change
  there makes the listing stale. The manifest, the icon and the listing itself always count.
- `record` only when the defaults don't fit (the generator's extensions need none). **Demo data** is fictional and
  rich enough to fill every screen shown (`extensions/pomodoro/scripts/demo-data.mjs`: a running round, tasks, two weeks of
  history, relative to now); an empty screen is never a screenshot. Add or extend the extension's own demo script.

`python3 tools/scripts/app-listing/listing.py check extensions/<id> --words` checks this part alone.

## 2. Make the pictures

```sh
tools/scripts/app-listing/make.sh extensions/<id>            # all of it, ~5 minutes
tools/scripts/app-listing/make.sh extensions/<id> --from compose   # again from a step, reusing the earlier ones
```

| Step | What happens | Needs |
|---|---|---|
| `build` | the web renderer (`packages/sdk/react`) and the extension (`npm ci && npm run build`) | Node |
| `record` | the extension starts on throwaway folders with its demo data, signed in through the preview (`serve.mjs --record`); every shot's screen is opened at a phone's and a desktop's width; every JSON answer and picture is kept in `~/.cache/ownwing-agent/store/<id>/recording.json`; then everything stops | Node, Chromium (Playwright) |
| `web` | the built renderer draws the web shots from the recording (`serve.mjs --replay`, no extension running), 1440 × 900 at 2×, the clock where it was recorded | Playwright |
| `iphone` | the simulator draws the iPhone shots natively from the recording (the `listing/<n>` dev route, `UIRecordedServer`): `tools/scripts/agent/mac.sh sim`, light then `--dark` | the Mac (`mac.sh host`) |
| `android` | Paparazzi draws the Android shots (`ListingShotsTest` reads `clients/android/app/build/listing/recording.json`), light and dark | Docker (`tools/scripts/agent/android.sh`) |
| `compose` | each picture is an HTML page (on the plain `ground`, so the app's pale frame and its full-colour logo both stand out; its logo and name, the headline in Gabarito, the shot in an iPhone, Android or browser frame), photographed by Playwright and saved as WebP; `listing.json` gets `generated` (the pictures and the digest) | Playwright |
| `check` | `listing.py check`: every word in its limits, every picture there at its size, the digest current | Python 3 |

All three platforms draw the **same recorded answers**: one moment, one set of data, so the slides agree. The
Mac asleep: say so, run `--from android`, and make the iPhone step when it answers (never ship a listing whose
iPhone slides show another platform's shot). Pictures the screens show (an `image`
block from the app) are recorded with them. The web and Android stand at the recorded moment; the iPhone
draws on the simulator's clock, so a running timer reads a few minutes on there (each slide is its own moment).
The worktree has no `local/`: give `mac.sh` the Mac with `MAC_HOST=user@host` when its list isn't there.

## 3. Look at them

Open every `store/*.webp` (Read shows images) in both themes. Each must pass:

- the screen is the real one, filled with demo data, nothing cut that matters (a phone shot bleeds off the bottom on
  purpose; the top of the screen shows), no error, no spinner, no "offline" mark;
- the headline fits in two lines on a phone slide and one or two on a web slide, nothing overlaps the device;
- light slides are light and dark slides dark, the app's colour is the only colour;
- the feature graphic reads at the size of a card (the name, the line, the device).

A wrong picture is fixed at its source: the demo data, the shot's `screen`, the words; a renderer's drawing bug in
the renderer (`tools/agent/trees/ui.md`); the frame or layout in `tools/scripts/app-listing/compose.mjs` (every app's).

## 4. Where it goes, and how it is caught

- Commit `store/` with the app. Community apps lists the app at a commit; ownwing.app (`docs/site/scripts/community-apps.mjs`)
  reads `store/listing.json` and the pictures at that commit and shows the feature graphic on the catalog card, the
  gallery and What's new on the app's page (`/apps/<id>/`).
- `./ownwing ext publish` copies `summary`, `description` and `categories` into the Community apps `app.yml` and refuses a
  missing, invalid or stale listing; `./ownwing ext check` warns about one.
- `tools/scripts/agent/checks.sh <id>` runs `<id>-listing` beside the extension's own checks: missing or stale fails.

Finish with `ownwing-workflow` (the extension's area, which includes its listing).
