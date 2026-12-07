# The app shell: one frame for every OwnWing web app

Read when building or changing an app's frame on the web (the top bar, the sidebar, search, the
avatar and its menu, the phone header and tab bar) or a settings screen on the web or the iPhone.
Photos and Files follow it; an extension's web UI follows it as far as it has the parts
(an app with one place has no sidebar, but the same top bar, search, avatar menu and settings).
Each app draws it in its own code (`shell.tsx` in Photos and Files, its own shell component in an
extension with a web app of its own) with its own tokens: the parts, sizes, order and behaviour below are the same
everywhere, only the app's accent changes. **Adaptive extensions get it from the web renderer**
(`packages/sdk/react`, `src/ui/app.tsx` and `places.tsx`): the brand pill with the extension's mark and name, the
first page's `tabs` as the sidebar's places (a place with id `settings` is also the avatar menu's Settings), you at
the sidebar's foot, the phone's header and floating tab bar. An extension never draws its own frame.

**Content is centred.** The page's content sits in the page's centred column (settings 720, a list or any page of
cards 760, the title on the column's edge), or is one centred composition (a hero screen: a timer, a clock, a
gauge). Never a page pinned to the start with an empty half beside it, nor a part pinned to each far edge.

**Look at it** before calling a web screen done: Playwright screenshots at 375, 768 and 1280 wide, light and dark,
the sidebar open and closed, next to OwnWing's and Files' at the same widths; they must read as one family.

Every measure, class and file, and the checklist a web screen passes: [brand.md](brand.md).

## Desktop (≥ 768 px wide)

A rounded shell (`--shell`, radius 34) on a darker canvas (`--canvas`), 12 px frame, 16 px inset.
Every bar is made of **pills**: `--surface`, a hairline border, `--pill-h` 56 px tall.

### The top bar, from the start of the line to its end

1. **Brand pill**, the twin of the open sidebar's user pill: the same box (`--surface`, hairline,
   radius pill, 56 px tall, the open sidebar's width, 248 px). Inside, the app's mark **in colour**
   (its gradient tile, the app icon, 30 px; never a black-and-white glyph) and wordmark (19 px,
   700) at the start, a link home; the sidebar toggle (a round 40 px
   button, `--ink-3`, hover `--surface-2`) at its end. **It never changes size**: when the sidebar
   closes, the pill stays as it is and only the toggle's icon changes, from collapse ("Hide the
   sidebar") to expand ("Show the sidebar"). An app with no sidebar keeps the mark and wordmark
   and has no toggle.
2. **App context**, only if the app has one (a switcher between the books or projects it holds). Never navigation:
   places live in the sidebar.
3. A flexible gap.
4. **App tools**, only if the app has them (a progress pill, a timer, a notifications bell), each
   its own pill or round 56 px button.
5. **Search**, always last, top right: a pill `clamp(240px, 28vw, 440px)` wide, magnifier 18 px,
   a placeholder that says what is searched ("Search your photos"), a key hint at its end (`/`
   focuses the field; `⌘K` when the field opens a command palette instead), a round 26 px clear
   button once there is text, Escape clears and leaves. Focus: a stronger border and `--shadow-md`.
   Where a page shows its own big search field, the top one steps aside (fades, stays in place).

### The sidebar (`.side`, `id="sidebar"`)

Every place in the app is here, grouped as in the iPhone module's More; the phone's tab bar is a
shortcut to its first places. Two widths: **open** 248 px (icon and label) and **closed** 56 px
(a rail of round icon buttons). Top to bottom:

1. **The primary action**, if the app has one (Files' black **New** pill; a round 56 px button
   when closed).
2. **The places**, one card per group (`--surface`, radius `--r-card`; a pill when closed). A group
   title above every group but the first (13 px, sentence case, `--ink-3`; hidden when closed).
   An item: 44 px tall, icon 20 px (filled for the open place), label 14.5 px / 520, radius pill. **Where
   you are**: the black indicator (`--primary`, label `--primary-ink`) that slides between items;
   hover `--surface-2`. A count is a small pill at the item's end (a red one for Trash), a corner
   badge when closed.
3. **App extras**, hidden when closed (Files' storage meter).
4. **You, at the foot**: the user pill (avatar 38 px, name 14 px / 600, `@username` 12.5 px
   `--ink-3`), the whole width; the avatar alone when closed. It opens the account menu toward the
   page.

**Open and close.** The toggle in the brand pill and `⌘\` / `Ctrl+\` (not while typing) switch it;
the button says "Hide the sidebar" / "Show the sidebar" (`aria-expanded`, `aria-controls="sidebar"`).
The choice is the browser's: `localStorage["ownwing-sidebar"]` = `open` | `closed`, written to
`<html data-sidebar>` **before the first paint** (the app's inline head script), so nothing jumps.
With no choice yet: open from 1100 px, closed below. The width, the page's inline-start padding and
the labels move together in 240 ms (`--ease-out`); none of it with reduced motion. A sliding
indicator measures again when the width transition ends.

**A peek while closed.** With a pointer that hovers (`(hover: hover) and (pointer: fine)`), resting
on the closed rail for 150 ms opens it **over the page**: the open width and labels, its own
`--surface` panel with `--shadow-lg` and radius `--r-card`, the page underneath not moving. Keyboard
focus entering the rail does the same. It closes again 250 ms after the pointer leaves (a
returning pointer cancels that), when focus leaves, on Escape, or once a place is chosen. A peek
never changes the stored choice; the brand pill's toggle still opens the sidebar for good (its
icon stays "Show the sidebar" during a peek). In code: `<html data-sidebar="closed">` plus a
`data-peek` on `.side`; the same 240 ms width transition, none with reduced motion. Touch screens
and phones have no peek.

### The avatar and its menu

The avatar is a circle in the app's accent (`--accent`, initials in `--accent-ink`, 600): the
first letters of the first and last names, else the username's first letter. The menu is the same
in every app and on the iPhone, in this order: who you are (name, `@username`), the app's own
items (on phones the ones the header has no room for: Refresh, Arrange, a timer…), **Settings**,
the app's extras (Keyboard shortcuts), **Your OwnWing account** ↗ (a new tab: the app's own
`/auth/account`, or the address its server hands the page), **All apps** ↗ (OwnWing's
launcher: the app's own `/auth/apps`; the iPhone shows its hub), a separator, **Sign out** (red). 240 px wide, radius 20, items 42 px, radius 12.

## Phones (< 768 px wide)

The layout follows the width only (`@media (max-width: 767px)`; the adaptive renderer's `COMPACT_QUERY`): a short
window from 768 wide (a phone on its side) keeps the desktop frame, as in OwnWing and Files.

- **Header** (64 tall: 10 above and under 44 px controls, plus the safe area), sticky and **transparent** (no band behind it: the page shows through; each control
  keeps its own surface so it reads over the page, like the iPhone's floating bar buttons): the brand (the colour mark 28 px and wordmark in a small pill of its own, or the app's
  context switcher) at the start; at the end the app's tools, **search** (a round 44 px pill that opens the
  search page or the palette: no field in the header) and the **avatar** (38 px in a 44 px target,
  no caret), which opens the same menu downward.
- **Tab bar**: a floating, **transparent** pill at the bottom, 14 from the edges and above the safe area
  (`--surface` at 75 %, a hairline, `--shadow-md`, no blur, no band behind it) with the first group's
  places (at most four) and **More** (a sheet with every other place, in the sidebar's groups); all of
  them when there are five or fewer. The black
  indicator slides to the open tab, which shows its label. The primary action is a round 64 px
  button beside it (Files' New).
- No sidebar.

## OwnWing in the frame

OwnWing (`apps/auth/web`) is an app like the others, with the same frame, tokens and font
(Geist, the canvas, the shell, pills, the black indicator); its accent is the OwnWing blue and its
mark the OwnWing tile (`marks.tsx`, in colour). Behind sign-in:

- **Brand pill** "OwnWing" with the sidebar toggle; **search** "Search settings, apps and people"
  (pages and rows of the settings, your apps, and for admins people and applications; Enter opens
  the first, the arrows move).
- **Sidebar places**, in the iPhone Settings' order: **Apps** (the launcher, home), **Your
  account**, **Sign-in & security**; then for admins, under "Admin": **People & groups**,
  **Single sign-on**, **Activity**; then **General**, **Server**. The user pill at the foot; its
  menu: who you are, Your account, Sign out (red, confirmed).
- **Pages**: every page, Home included, in one column at most 720 px wide, centred in the page area
  (`.page`): the grouped-list settings pages (below) under a page head, Home's bento under its greeting.
- **Phones**: the header (the mark and "OwnWing", search, avatar) and the tab bar: Apps, Your
  account, Sign-in & security, and More (the rest, in the sidebar's groups); a non-admin with five
  places or fewer gets them all.
- **The brand pages** (sign-in, setup, welcome, consent, denied) stay single centred cards with no
  frame, on the same canvas, font and tokens, the OwnWing mark in colour on top.

The iPhone shows the same places natively (the hub is Apps; Settings holds the rest in the same
groups and order), so a place added to one side is added to the other in the same change.

## A settings screen, web and iPhone

The structure is SKILL.md § A settings screen; concretely:

- **Web**: one column, at most 720 px, under a page head "Settings". Groups use OwnWing's grouped
  list (`apps/auth/web/src/styles.css`: `.group`, `.group-head`, `.cells`, `.row`, `.chip`,
  `.group-foot`) drawn with the app's tokens: a group title (13 px), a card of rows with hairlines
  inset to the text, a footer under it. A row: a 29 px **icon chip** (white glyph on a coloured
  rounded square), the label, a value in `--ink-3` at the end, a chevron when it opens something.
  An app whose settings have sub-pages lists them the same way, with a sticky list column
  from 900 px (the open page `accent-soft`, its label in the accent).
- **iPhone**: `Form`/`List` with `.insetGrouped`, a large title, `SettingLabel` + `IconChip` from
  OwnWingUI, footers under groups.
- **The groups, in order, on both sides**: **You** (the person's card: avatar, name, "OwnWing,
  devices and sign-in", opening Your OwnWing account) · the app's own groups · **General**
  (Appearance: the accent, "Light or dark" → Your OwnWing account) · **About** (version, server,
  credits) · **Sign out**, alone, red, last.
- **Same rows, same words**: each row has the same label, the same value format (a size, a time ago,
  a date) and the same place on the web and the iPhone. One that can't exist on one side (keyboard
  shortcuts on the phone) gets a dated row in `tools/agent/parity.md`. Whether a setting is this
  device's or the person's is said the same way in both footers.
- Destructive rows (Empty trash, Remove) are red, in their own group at the end of their section,
  and confirm in the app's own dialog (never `window.confirm`).
