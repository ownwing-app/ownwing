---
name: ownwing-design
description: "Applies OwnWing's Apple-like interface design on the web, iPhone and Android, the same on each: brand tokens (blue accent, grouped backgrounds, inset cards, light and dark), type, the app shell every web app shares (top bar, collapsible sidebar, search, avatar menu, phone header and tab bar), the Apple Settings structure kept the same on web and iPhone, and the sign-in, waiting and error pages. Use when designing or restyling an OwnWing screen or page, changing an app's top bar, sidebar, search field, avatar or account menu, building a settings screen, styling OwnWing ID's sign-in, consent, setup or account pages, an app's sign-in or error page, Home (OwnWing ID's start page, the iPhone's and Android's hub) and its search, the iPhone hub or settings, or when a page looks off-brand. Icons and logos: ownwing-icons."
---

# OwnWing design

OwnWing should feel like a first-party Apple app that runs on your own server: calm, grouped,
legible, one blue accent, the logo used with restraint. The brand comes from the owner's drawing
(`docs/brand/ownwing-source.svg`) and its Apple-blue tile. **Blue everywhere OwnWing speaks** (OwnWing
ID, the iPhone shell, sign-in, settings); inside an app (Photos, Files, an extension) its
own accent may lead, but its sign-in, waiting and error pages are OwnWing's, so blue.

## Style a screen or page

1. Take the tokens, never new colours: [references/tokens.md](references/tokens.md) (colours, radii,
   spacing, type, motion).
   - **Web**: each app defines the shell's tokens as CSS variables in its own stylesheet (light,
     then `prefers-color-scheme: dark`, then the app's theme switch if it has one);
     `apps/files/web/src/styles/tokens.css` is the reference, OwnWing ID's
     `apps/auth/web/src/styles.css` the reference for the grouped list. Server-rendered pages (Rust
     sign-in callbacks, an extension's) inline the same variables.
   - **iPhone**: `OwnWingUI`'s `Palette` (`Color(light:dark:)`); `List` / `Form` with
     `.insetGrouped`, `NavigationStack`, `.tint(Palette.accent)` on the shell, system materials for
     sheets.
2. An app's frame (top bar, sidebar that opens and closes, search, avatar menu, phone header and
   tab bar): [references/app-shell.md](references/app-shell.md), the same parts and sizes in every
   app. Home (OwnWing ID's start page and the phones' hub, one screen) and the search across the
   apps: [references/home.md](references/home.md). A settings screen: the structure below, drawn as that reference says. A sign-in, waiting or
   error page: [references/brand-moments.md](references/brand-moments.md).
3. Design it once for every system: the same parts, order, words and spacing on the web, the
   iPhone and Android (and the desktop apps where it applies), each in its own controls (the
   web's grouped list, SwiftUI, Material 3 Expressive), from the same tokens, light and dark.
   Write the screen's spec where all three read it (a `references/` page like `home.md`) when it
   is more than a row.
4. Look at it on each: web at 375, 768 and 1280 px, light and dark, with Playwright screenshots;
   iPhone with `tools/scripts/agent/mac.sh sim --route <route>` and again with `--dark`; Android with
   its Paparazzi shots (`tools/agent/trees/android.md` § See it). Then measure it on each (§ The
   spacing checklist).
5. Finish with `ownwing-workflow` (checks, a parity row on every system).

## The spacing checklist

Before any screen ships, measure it on every system it runs on (web at 375 and 1280, the iPhone, Android)
against [references/tokens.md](references/tokens.md) § Spacing and components, and fix the shared
component or token, not the one screen:

- [ ] **Distances are on the scale** (2, 4, 8, 12, 16, 24, 32, through the `space` tokens; 28 between
      groups and the web's 28 gutter are the named exceptions); no one-off 3, 6, 10 or 14 between things.
- [ ] **One edge per page**: on a phone the title, cards and group titles all start 16 from the screen's
      edge; on the web the title sits on its column's edge. A list or form inside a stack adds no
      second gutter.
- [ ] **A tagline breathes**: 8 under a large title (4 under an inline one), 15 px, line height 1.5,
      the secondary text colour; the page head ends 24 above the content on the web, 16 on phones.
- [ ] **Groups**: title 8 above its card and inset 16; footer 8 under it; 28 to the next group.
- [ ] **Segmented controls**: 40 tall, a 4 inset around the selected pill on every side, the pill's
      radius the track's minus 4, equal segments, labels centred. iPhone `SegmentedPicker`, never
      `.pickerStyle(.segmented)`.
- [ ] **Rows, buttons, fields at their heights**: rows 52 (68 with a subtitle), main buttons 50,
      inline capsules 44 (small 32), fields 50 with 16 inside; nothing tappable under 44.
- [ ] **Nothing floats over content**: a tab bar, accessory, progress or selection bar reserves its height
      + margin + the safe area under the page; an even inset inside, 44 tap targets, tabular numbers,
      the same icons on every system.
- [ ] **The three systems side by side** at the same width: same spacing, same rhythm (Android in its
      own Material shapes).

## A settings screen (the Apple Settings structure)

Every settings screen (OwnWing ID's account and admin, the iPhone's Settings, an app's settings):

1. **Top**: the person's card (avatar, name, "OwnWing ID, devices and sign-in") as the first
   tappable group; on admin pages, the install's card (its name, the OwnWing mark, its address).
2. **Groups of rows**, inset, rounded, hairline-separated. A row: a 29 px **icon chip** (white glyph
   on a coloured rounded square, the app-mark family: `ownwing-icons`), a label, an optional value
   in `label-2` on the right, a chevron when it opens a page; toggles sit where the chevron would.
   One idea per group; 2–7 rows.
3. **Footers** under a group: the consequences in one or two plain sentences (`label-2`, 13px).
4. **Navigation**: iPhone, a `NavigationStack` with large titles; web, the app shell
   ([references/app-shell.md](references/app-shell.md)): the places in its sidebar (the phone's
   tab bar and More), each page a grouped list in the main area. Detail pages repeat the pattern; destructive actions are the last group, alone, red text, with
   a confirmation.
5. **Order** (adapt, don't invent new top-level things): You (profile) · Apps (each with its mark)
   · Sign-in & security (passkeys, passcode, two-step, devices, Face ID on the phone) · People &
   groups (admins) · Single sign-on (applications, protected sites, roles) · General (appearance,
   language, notifications) · Server (address, certificate, about, version) · Sign out. An app's
   settings: You · its own groups · General · About · Sign out.
6. **Every system matches**: the same groups, rows, words and value formats in the same order on
   the web, the iPhone and Android; a row one can't have gets a dated cell in `tools/agent/parity.md`.

## Don'ts

- No navigation in the top bar: an app's places are in its sidebar (and the phone's tab bar).
- No second avatar style, account menu order or search field shape: one, from the app shell.
- No black buttons where OwnWing speaks (sign-in, consent, setup, errors: the primary is the blue
  accent); inside an app's frame black is the indicator and its one primary action (Files' New).
  No orange (the retired "Home orange"), no ink-tile app icons.
- One typeface on the web, Geist (Noto Sans Arabic for Arabic), the same in every app; the
  system font (SF) on the iPhone. No other fonts, no gradients behind text, no glass on the web
  (the owner dislikes glassmorphism). The one exception is Home's arriving glow (`references/home.md`
  § Arriving): a soft accent light at the top of the page, nowhere else.
- No new colours: a state takes one of the tokens.
- No settings page that is one long form: groups with footers.
- No screen that diverges between systems: a part, word or behaviour on one is on all of them,
  unless the owner said otherwise.
