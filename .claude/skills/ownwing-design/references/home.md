# Home: one screen on every system

Read when changing OwnWing's start page (`/`, `apps/auth/web/src/Home.tsx`), the iPhone's hub
(`clients/ios/OwnWing/App/HubView.swift`) or Android's (`clients/android/.../app/HubScreen.kt`). They
are one screen: the same parts, order, words, sizes and behaviour, each in its system's look. The web
and the iPhone draw OwnWing's rounded-square marks and grouped cards; Android draws Material 3
Expressive's (owner, 2026-12-06): the marks in the launcher's circle, the cards on `surfaceContainer`
over `surface` with Material's corners, its 56 dp search bar, the results as a segmented list. Change all
three together (`tools/agent/parity.md` § Home and search) and compare their screenshots side by side.

## What it holds, top to bottom

On the web Home is the page's column, 720 wide at most, centred (owner, 2026-12-06); the phones' is the screen's width.
 (owner, 2026-12-06: a home, not a list)

Home is a place you arrive in, after the owner's references (two smart-home app shots): a big two-line
greeting under a soft glow, a pill search, and cards (a bento) rather than rows and an icon grid.

1. **The top row**: the date, small (`Monday, December 7`, weekday + month + day in the person's
   language, 15 secondary) at the start; the avatar at the end on the phones (40, the accent fill,
   white initials; it opens Settings / the account sheet). On the web the frame holds the avatar
   (the sidebar's foot from 768 px, the header under it), so the date stands alone.
2. **The greeting**, big, on two lines, left-aligned: the greeting of the hour on the first,
   regular weight (`Good morning`: night before 5, morning before 12, afternoon before 18, evening
   after), the person's first name on the second, bold. Both 44 (web 44 px, phones 44 pt / sp), line
   height 1.05, −0.6 tracking; a long name gets smaller to stay on one line (down to 28), never wraps.
   Read aloud as one sentence (`Good morning, {name}`).
3. **Search**: one full-width pill (48 high, fully round), `Search your apps`, a magnifier at the
   start and a clear button once something is typed; the card colour with a hairline border. On the
   web it is the page's own field: the top bar's pill (which searches Settings) is hidden on Home.
4. **Results** replace everything under the field while the query is at least 2 characters
   (trimmed; 250 ms after the typing stops). They come from one place for everyone, OwnWing's
   `GET /api/search?q=&limit=5` (`packages/contracts/workspace/README.md` § Search): one group per
   app, in the apps' order, each headed by the app's mark (20) and name; a row is the hit's thumbnail
   (36, radius 8) or its app's mark, the title on one line and the subtitle on one line under it, all
   in one inset grouped list per app.
   - While asking: `Searching…`. Nothing found: `No results for “{query}”`. Apps that didn't
     answer: a footer `Not searched: {apps}`.
   - A tap opens the hit: the web goes to its address; the phones open the app's module at the hit
     when they have that module (its path on the app's address), else the browser.
5. **Today**, only when there is something (OwnWing's `GET /api/hub`, `today`): the title `Today`,
   then a bento of up to three cards in two columns:
   - **Next** (the left column, two rows tall; alone, it is one row across both columns): the accent
     fill, white text. `Next` at the top start (13 semibold, 80 % white), a round chip at the top end
     (32, white at 20 %) with the item's app mark at 20; at the bottom the time big (34 bold:
     `3:00 PM`, `All day`, `Overdue` or `Today`), the title under it (15 semibold, one line) and the
     subtitle (13, 80 % white, one line). It is the first event of Today (`/api/hub` holds what is still to
     come), else the first reminder. A tap opens it.
   - **Calendar** and **Reminders** (the right column, one above the other; each only when it has
     something today): the card colour. The app's name at the top start (13 semibold, secondary), its
     mark (28) at the top end, at the bottom the count big (34 bold, primary) and under it
     `{n, plural, one {event today} other {events today}}` or `{n, plural, one {reminder due} other
     {reminders due}}` (13 secondary). A tap opens the app.
6. **Apps**, always in two groups (owner, 2026-12-06), each its title then its own bento of cards:
   **`Workspace`**, OwnWing's own apps in their fixed order (Photos, Files, Notes, Calendar,
   Reminders, Contacts), then **`More apps`**, the extensions in the launcher's order. Protected
   sites (Uptime Kuma, Portainer) are not on Home on any system: they live in
   Settings › Single sign-on (owner, 2026-12-06). A group with nothing in it is left out, title and all.
   - **An app card**: the card colour, radius 22, 104 high, 14 inside; the app's mark (44, a rounded
     square, radius 22.5 % of its size) at the top start, its name at the bottom start (15 semibold,
     one line, ellipsis). Two columns under 600, three from 600. No badge, no status text: a card
     whose app can't be used yet (a phone still connecting, failing, or not set up) is drawn at 40 %
     opacity and stays tappable. A web app with no module on a phone opens in the browser. No apps:
     `No apps yet. Your OwnWing admin chooses which apps you get.`
   - **The mark**: a core app's own (the icon family, drawn natively from the same numbers); an
     extension's own icon from its manifest: the web draws `/icons/ext/<id>.svg`, the phones the PNG
     OwnWing renders from it (`mark` on `/api/apps`, `/icons/ext/<id>.png`). An extension with
     none: its first letter, white, semibold, half the mark's height, on its launcher colour
     (`color`), in the same rounded square, on every system.

Nothing else: no quick actions, no recent files, no memories, no "needs you", no count of connected
apps, no tagline, no second launcher button. Each app's own screens hold those.

## Measures

| | Value |
|---|---|
| Page gutter | 20 (phones, web under 600); the web's page column from 600 |
| Content width | at most 720, centred |
| Top row → greeting | 14; greeting → search 22 |
| Search → first section | 28; between sections 28 |
| Section title | 20 bold, primary, −0.3 tracking (web 20 px 700; the phones 20 pt / sp), sentence case; 12 above its cards |
| Bento | gap 10; card radius 22, 14 inside; the count cards 112 high, Next 2 × 112 + 10 (234); app cards 104 high (less clips their words) |
| Rows (results) | one inset grouped list per app (a single rounded card, hairlines inset to the text's start), 52 min height; Android a segmented list (tiles 2 dp apart, 20 / 4 dp corners), 56 min height |
| Press | a card presses to 0.97 (web: it lifts 2 on hover) |

Colours are the tokens only ([tokens.md](tokens.md)): the background is the grouped background
(web `shell`, iPhone `Palette.bg`, Android `surface`), cards on `surface` / `Palette.card` /
`surfaceContainer`, text in the three label strengths, the accent for Next and the glow. Light and dark both,
from the same tokens.

## Arriving: the entrance (owner, 2026-12-06)

Home is not a static page: arriving on it plays one short choreography, the same on the three systems
(the same order, delays and distances), so it feels like walking into your own place rather than a
list. It plays when Home first appears in a session (the web: the page loads; the phones: the app opens or
someone signs in), not when coming back from an app or another page, closing Settings or clearing the
search: then everything is simply there.

| When (ms) | What | How |
|---|---|---|
| 0 → 900 | **The glow**: a soft radial light of the accent behind the top of the page: an ellipse filling a box from 20 outside the content's sides, from 10 above the top row, 420 high, centred in it and fading to nothing at its edges (22 % opacity light, 34 % dark at its centre) | opacity 0 → 1 and scale 1.15 → 1, `ease-out`; it then stays still. The only colour wash Home has; no glass |
| 0 | **The top row** (date, avatar) | opacity, 300 ms |
| 120 / 220 | **The greeting**: its first line, then the name | each opacity 0 → 1 and 20 → 0 up, 560 ms, `ease-out` (cubic-bezier(0.23, 1, 0.32, 1)) |
| 420 | **The search pill** | opacity, 12 → 0 up, 420 ms |
| 540, + 70 per card | **Today**: its title, then Next, Calendar, Reminders | each card opacity 0 → 1, 18 → 0 up and scale 0.96 → 1, 520 ms `ease-out`; the counts count up from 0 to their number over 700 ms (ease-out), starting with their card |
| 760, + 40 per card (More apps after Workspace) | **Workspace, then More apps**: each title, then its cards in reading order | the title opacity, 300 ms; each card opacity 0 → 1 and scale 0.9 → 1 with a soft overshoot (a spring: response 0.5 s, damping 0.75; web cubic-bezier(0.34, 1.4, 0.64, 1), 560 ms) |

- Everything after the glow is done within about 1.5 s; a tap or typing in the field is never blocked
  while it plays.
- **Search results** arrive the same way: each group's rows opacity 0 → 1 and 10 → 0 up, 300 ms,
  30 ms apart.
- **Reduced motion** (the system's setting, and the phones' own animations switch): no movement, no
  scale, no counting; the glow is there at once, and the rest fades in together over 200 ms.
- A screenshot is taken after the entrance has finished.

## Look at it

The three screenshots draw the same data so they can be compared side by side: Alice Martin,
Monday 2026-12-07 9:00 UTC, Today from `packages/contracts/auth/hub.json`, the search for "lease" from
`packages/contracts/auth/search.json`, and the apps Photos, Files, Notes, Calendar, Reminders, Contacts
and Pomodoro (its mark `packages/contracts/auth/pomodoro-mark.png`), all ready. The committed set is
`docs/screenshots/home/` (light, dark, search on each).

- Web: `cd apps/auth/web && DEV_PROXY=<a running OwnWing> npm run dev`, or the page drawn on the
  fixtures (`apps/auth/web/scripts/home-shots.mjs`): Playwright at 375, 768 and 1280 px, light and
  dark.
- iPhone: `tools/scripts/agent/mac.sh sim --route hub` (and `--dark`), `hub/search-<text>` for the
  results.
- Android: the `Hub*ShotsTest` scenes (Paparazzi, `tools/scripts/agent/android.sh recordPaparazziDebug --tests
  'app.ownwing.Hub*ShotsTest'`), or the emulator, `tools/scripts/agent/android-emu.sh dev --route hub`.
