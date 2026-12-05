---
name: ownwing-design
description: "Applies OwnWing's Apple-like interface design on the web and iPhone: brand tokens (blue accent, grouped backgrounds, inset cards, light and dark), type, the app shell every web app shares (top bar, collapsible sidebar, search, avatar menu, phone header and tab bar), the Apple Settings structure kept the same on web and iPhone, and the sign-in, waiting and error pages. Use when designing or restyling an OwnWing screen or page, changing an app's top bar, sidebar, search field, avatar or account menu, building a settings screen, styling OwnWing ID's sign-in, consent, setup or account pages, an app's sign-in or error page, the iPhone hub or settings, or when a page looks off-brand. Icons and logos: ownwing-icons."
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
   app. A settings screen: the structure below, drawn as that reference says. A sign-in, waiting or
   error page: [references/brand-moments.md](references/brand-moments.md).
3. Look at it: web at 375, 768 and 1280 px, light and dark, with Playwright screenshots; iPhone with
   `tools/scripts/agent/mac.sh sim --route <route>` and again with `--dark`.
4. Finish with `ownwing-workflow` (checks, a parity row for any web/iPhone behaviour change).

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
6. **Web and iPhone match**: the same groups, rows, words and value formats in the same order on
   both; a row one side can't have gets a dated row in `tools/agent/parity.md`.

## Don'ts

- No navigation in the top bar: an app's places are in its sidebar (and the phone's tab bar).
- No second avatar style, account menu order or search field shape: one, from the app shell.
- No black buttons where OwnWing speaks (sign-in, consent, setup, errors: the primary is the blue
  accent); inside an app's frame black is the indicator and its one primary action (Files' New).
  No orange (the retired "Home orange"), no ink-tile app icons.
- One typeface on the web, Geist (Noto Sans Arabic for Arabic), the same in every app; the
  system font (SF) on the iPhone. No other fonts, no gradients behind text, no glass on the web
  (the owner dislikes glassmorphism).
- No new colours: a state takes one of the tokens.
- No settings page that is one long form: groups with footers.
