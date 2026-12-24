---
name: ownwing-design
description: "Applies OwnWing's brand to a screen on the web, iPhone and Android: one house, every app a room with walls in its own pale colour and the content on a plain sheet, flat drawings with no outlines, the flock on quiet pages, Gabarito titles, the shared tokens and stylesheet, the app shell every web app shares (top row, collapsible sidebar, search, bell, avatar menu, phone header and tab bar), settings screens kept the same on each system, Home with its app library, sign-in, waiting and error pages. Use when designing or restyling any OwnWing screen or page, changing an app's top row, sidebar, search field, avatar or account menu, building a settings screen, styling sign-in, consent, setup or account pages, an app's sign-in or error page, Home and its search, the notifications, or when a page looks off-brand. Icons and logos: ownwing-icons."
---

# OwnWing design

**The brand book is `docs/brand/system/book/`** (start at its `README.md`: the idea, the seven principles,
the quick rules; then voice, logo, colour, flock, room, systems, adding). It wins over anything here. In one
breath: your cloud is a house of your own; every app is a room whose walls are its pale colour, its logo and buttons the full one; the content lies
on a plain sheet; everything is flat colour and nothing has an outline (no dark border on a button, card, window or drawing); one bird stands on the quiet
pages; the logo, a flat blue bird that is a house, stands free; nothing is a puzzle.

## Where the look lives

| What | Source | Never edit |
|---|---|---|
| Every colour, size, radius, spring | `docs/brand/system/tokens.mjs` | each app's `tokens.css`, `Palette`, `ui/theme` colours |
| The web room every app shares (frame, buttons, rows, sheets, menus…) | `docs/brand/system/shell.css` | each app's `shell.css` |
| The quiet page (sign-in, waiting, errors a server draws) | `docs/brand/system/moment.css`, `drive-page.html` | each server's `src/moment/`, `clients/drive/page.html` |
| The logo, app logos, birds, house | `docs/brand/system/draw.mjs`, `docs/brand/flock/flock.js` | any `.svg`, `.png`, `Drawings.swift`, `mark_*.xml` |

After a change to a source: `node docs/brand/system/assets.mjs` (needs `npm ci` in `apps/files/web` and
Chromium; `CHROME=<path>` picks one). It rewrites every copy on every system.

## Style a screen

1. **Take the parts that exist.** Web: the classes of `shell.css` ([references/brand.md](references/brand.md)); an app's own
   stylesheet holds only what no other app has. iPhone: OwnWingUI. Android: `app.ownwing.ui`.
2. **Take the tokens** ([references/tokens.md](references/tokens.md)), never a new colour, radius or distance.
3. The frame: [references/app-shell.md](references/app-shell.md). Home and the search across the apps:
   [references/home.md](references/home.md). Notifications: [references/notifications.md](references/notifications.md). Sign-in,
   waiting, errors: [references/brand-moments.md](references/brand-moments.md).
4. **Design it once for every system**: the same parts, order, words and logic on the web, the iPhone
   and Android, each with its own controls (the book's *Three systems*). An iPhone never shows a Material
   button; an Android phone never shows an iOS switch.
5. **Build, look, compare, fix.** Run it on throwaway data, photograph it (web at 390, 820 and 1360, light
   and dark, the sidebar closed, the sheets and menus; iPhone `tools/scripts/agent/mac.sh sim --route <route>`,
   again with `--dark`; Android its Paparazzi shots), read every image, put it beside the same kind of
   screen in Files (content) or OwnWing (settings), and fix the shared part, not the one screen.
6. Finish with `ownwing-workflow` (checks, a parity row on every system).

## A settings screen

1. The page's title on the wall; a person's or app's page carries its avatar or logo beside its name.
2. **Groups of rows** straight on the sheet, in one centred column (720 at most on the web): a small title,
   rows with hairlines, a footer with the consequence in one or two plain sentences. A row: an icon on a
   soft tile of the app's colour, a label, a value at the end, a chevron when it opens a page, or a switch.
3. **Order**: You · Apps · Sign-in & security · People & groups (admins) · Single sign-on · General ·
   Server · Sign out. An app's settings: You · its own groups · General · About · Sign out.
4. Destructive rows are last, alone, in `danger`, and ask first in the app's own dialog.
5. **The same groups, rows, words and value formats on every system**; one that can't exist somewhere
   gets a dated cell in `tools/agent/parity.md`.

## The checklist

- [ ] One wall on the screen (`--accent-soft`), flat, straight-edged and still, `--ink` on it; `--accent` only for the logo, the main button and what is chosen.
- [ ] Everything read or filled in is on the sheet, on `ground` inside it, or on a well; never on the wall.
- [ ] Text 4.5:1, large text and icons 3:1, light and dark; the bright app colour is never text (`--accent-text`).
- [ ] Every control 44 px (48 dp), a name, a focus ring; no text under 13.
- [ ] Distances from the scale (2, 4, 8, 12, 16, 24, 32); a grid's gap 10.
- [ ] A list, a form or a menu has no bird; an empty, finished, locked or failed page has exactly one.
- [ ] Works at 360 wide, with 200 % text, right to left, and without motion.
- [ ] The same words and order on the web, iPhone and Android.

## Don'ts

- No glass, gradient, glow, texture or water; no shadow but `--shadow-float` under what floats.
- No logo in a box: only a phone's or a Mac's home-screen icon has the blue ground.
- No puzzle piece, anywhere: a count is a row of plain bars (`Steps`), an app's logo is a tile, and in the house an app
  is a lit window (`flock.js` `house()`).
- No second avatar, menu order, search field, button or empty state: the shared one.
- No navigation in the top row; no settings page that is one long form.
