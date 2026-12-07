# OwnWing's brand on the web (and the Mac, § 11): the guide to replicate it

Read first for **any** web screen: a core app's page, an extension's web, the adaptive renderer
(`packages/sdk/react`), a brand page. Everything here is measured from the apps as they run (OwnWing
ID's `apps/auth/web/src/styles.css` and `shell.tsx`, Files' `apps/files/web/src/styles/tokens.css`,
`app.css` and `shell.tsx`; Photos, Notes, Calendar and Contacts share Files' frame), with each value's
token or class and the file that holds it. A new screen that follows it can't be told from OwnWing or
Files; one that doesn't is off-brand, however tidy it looks. Exact token tables: [tokens.md](tokens.md);
the shell's behaviour in prose: [app-shell.md](app-shell.md); Home: [home.md](home.md); sign-in, waiting,
errors: [brand-moments.md](brand-moments.md).

**The two references to put your screen beside:** OwnWing (a settings app: a centred 720 column of
grouped lists) and Files (a content app: a list or grid that fills the page). Every check in § 9 is "does
it look like one of them".

## 1. Principles

What makes OwnWing look like OwnWing:

1. **Calm.** Greys with a faint violet hue (oklch, hue 285–300), white cards, one colour at a time.
   Nothing shouts: no gradients behind text, no glass or blur, no borders thicker than a hairline,
   shadows only on things that float (menus, sheets, the sidebar's peek, the black indicator).
2. **Grouped.** Content sits in rounded `surface` cards on the `shell` grey: Apple's inset grouped
   list on the web (group title, card of rows with inset hairlines, footer). A settings page is groups
   with footers, never one long form.
3. **Apple-like, on the web.** The proportions of iOS Settings and Finder (52 rows, 29 icon chips,
   51 × 31 switches, 44 targets, large titles), drawn in Geist with the web's own idioms (hover, `/`
   to search, `⌘\` for the sidebar, focus rings). Not an iOS costume: no status bars, no fake
   navigation bars, no SF on the web.
4. **One blue where OwnWing speaks.** OwnWing, sign-in, consent, setup, waiting and error pages
   use the OwnWing blue (`#1068F0`, dark `#3D8BFF`). **Inside an app its own accent leads** (Files'
   iris, Photos' yellow, an extension's manifest colour): links, toggles, focus, the avatar, Next on Home.
5. **Black is structure.** "Where you are" is the black indicator (`--primary`, white in dark) sliding
   under the open place; inside an app's frame its one primary action is black too (Files' New). Never
   a black button where OwnWing speaks (sign-in's primary is the blue).
6. **Pills everywhere in the frame.** The brand, search, the user, tools and the tab bar are 56 px pills
   (`--pill-h`) on a 34 px rounded shell; places are pills inside cards.
7. **Content in the middle.** A page is either a **centred column** (settings, a form, a detail, Home:
   at most 720, `margin-inline: auto`) or **fills the page area** between its gutters (a file list, a
   photo grid, a calendar). Never a fixed-width column pinned to one edge with empty space beside it.
8. **One frame for every app.** Same shell, same parts, same sizes, same order; only the accent, the
   mark, the wordmark and the places change.

**What it is not:** a dashboard template (no top navigation tabs, no coloured header band, no
breadcrumbs as the main navigation), Material on the web, a dark-by-default "dev tool", a landing page
inside an app (no hero gradients, no marketing type), a white page with a grey sidebar strip, a list
squeezed into the left half of a wide window.

## 2. The app shell at each width

Implemented in `apps/auth/web/src/shell.tsx` (TopBar, SideColumn, UserMenu, MobileTop, TabBar) and
`apps/files/web/src/shell.tsx`, styled by `apps/auth/web/src/styles.css` § the desktop frame and
`apps/files/web/src/styles/app.css` § the desktop frame. The frame's numbers are tokens on `:root`:

| Token | Value | What |
|---|---|---|
| `--frame` | 12 | the canvas margin around the shell |
| `--inset` | 16 | the shell's padding (top bar, sidebar) |
| `--pill-h` | 56 | every pill of the frame |
| `--top-h` | `frame + inset + pill-h + 18` = 102 | where the page and the sidebar start |
| `--side-open` / `--side-w` | 248 / 248 or 56 | the sidebar's widths; `--side-w` follows `<html data-sidebar>` |
| `--side-t` | 240ms | the sidebar's width transition (`--ease-out`) |
| `--r-shell` | 34 | the shell's corners |

### Desktop, sidebar open (≥ 768 wide; open by default from 1100)

The window is `--canvas`; inside a 12 margin, the shell
(`--shell`, radius 34) is drawn by `.frame-edge` (a fixed ring of canvas colour, so the page scrolls
inside the rounded shell). `body` is `--shell`.

- **Top bar** (`.top`, fixed): padding 16 16 18, `--shell` behind it, `justify-content: space-between`,
  gap 22. Start: the brand pill. End: the app's tools (if any) and search, always last.
- **Brand pill** (`.logo-pill.pill.panel`): 248 × 56, the open sidebar's width, padding-inline 12 7,
  gap 6. Inside: a link (`.brand`, 44 tall, gap 10) holding the app's mark **in colour** at 30 px
  (`.mark`, `filter: drop-shadow(0 4px 8px oklch(0 0 0 / 0.18))`) and the wordmark (`.wordmark`, 19 /
  700, −0.03em, line height 1); at the end the sidebar toggle (`.side-toggle`: 40 round, `--ink-3`, hover
  `--surface-2` and `--ink-2`, icon 20: `SidebarCollapse` open, `SidebarExpand` closed). **The pill never
  changes size**; only the toggle's icon changes.
- **Sidebar** (`.side#sidebar`, fixed from `--top-h` to `frame + inset` above the bottom, at `frame +
  inset` from the start edge): a column, gap 14, holding
  1. the app's primary action if it has one (Files' black **New** pill, 56 tall, padding-inline 18 26,
     15.5 / 620, `--shadow-ind`);
  2. **the places**, one card per group (`.side-card.panel`, padding 5, radius `--r-card` 24; Files'
     `.side-nav` padding 6). A group title above every group but the first (`.side-title`: 13, `--ink-3`,
     padding-inline 14, 6 under it). Items (`.side-item`): 44 tall, padding-inline 12, gap 12, 2 apart
     (`.slide-col` gap 2), radius pill, icon 20 (regular; **filled** for the open place), label 14.5 / 520
     `--ink-2`; hover `--surface-2` and `--ink`. **The selected item** is the black indicator
     (`.slide-ind`: `--primary`, `--shadow-ind`, radius pill) that slides between items in 420 ms
     `--ease-in-out` (`useSlideIndicator`, `apps/auth/web/src/motion.ts`), its label `--primary-ink`;
  3. app extras (Files' storage meter), hidden when closed;
  4. **you, at the foot** (`.side-foot`): the user pill (`.user-pill.pill.panel`, full width × 56,
     padding-inline 8 16, gap 10): the avatar (38, `.avatar.me`), the name (14 / 600) over `@username`
     (12.5 / 500, `--ink-3`). Hover or open: the border goes `--line-strong`.
- **The page area** (`.page-area`): padding-top `--top-h`, bottom `frame + 96` (ID) / `frame + 120`
  (Files); inline-start `frame + inset + side-w + 32` (ID; Files and its siblings `+ 22`), inline-end
  `frame + 48`. It moves with the sidebar (`padding-inline-start` in 240 ms).
- **Search** (`.search-pill.pill.panel`): § 6.

### The avatar and the account menu

The avatar is the **user pill at the sidebar's foot** on desktop (never in the top bar) and the 38
avatar in a 44 target at the end of the phone's header. It's a circle in the accent with white
initials (`.avatar.me`: 38, 14 / 600; first letters of first and last name). The menu (`.menu`,
`.account-menu`): min 240 wide (max `min(300, 100vw − 24)`), padding 6, radius 20, `--surface`, hairline
`--line`, `--shadow-lg`, in with `menu-pop` 170 ms (scale 0.95 → 1, fade). From the sidebar it opens
**toward the page** (`.menu-wrap.at-side`: its bottom on the pill's, 14 to its side); from the phone's
header it opens down (fixed, `safe-t + 62` from the top, 12 from the end). Order: who you are
(`.menu-head`: name 600 over `@username` 12.5 `--ink-3`, a hairline under), the app's own items,
Settings, the app's extras (Keyboard shortcuts), Your OwnWing account ↗, All apps ↗, a separator, Sign
out (red). Items (`.menu-item`): 42 min, padding-inline 12 10, gap 12, radius 12, 14.5 / 500, icon 17
`--ink-3`; hover or keyboard focus `--surface-2`. Arrow keys move, Escape closes and refocuses the pill.

### Desktop, sidebar closed (a rail)

`<html data-sidebar="closed">` sets `--side-w: 56px`. Every item keeps its place: the cards become 56
wide capsules (radius 28), labels, group titles (`grid-template-rows: 0fr`) and the user's text fade
(`opacity` 0, 200 ms), icons stay 12 from the card's edge (the rail's centre), the user pill shows the
avatar alone, New becomes a 56 round button. The page area's start padding shrinks with it, so a
centred column moves to the new centre.

- **Toggle**: the brand pill's button, or `⌘\` / `Ctrl+\` (not while typing). `aria-expanded`,
  `aria-controls="sidebar"`, label "Hide the sidebar" / "Show the sidebar".
- **Remembered**: `localStorage["ownwing-sidebar"]` = `open` | `closed` (the same key in every app),
  written to `<html data-sidebar>` **before first paint** by `public/theme.js` (`apps/auth/web/public/theme.js`,
  `apps/files/web/public/theme.js`) and kept by `look.ts` (`apps/auth/web/src/look.ts`). With no choice:
  open from 1100 px, closed below, and it follows the window across 1100 until someone chooses.
- **Peek**: on a hovering pointer, resting 150 ms on the closed rail opens it **over** the page
  (`.side[data-peek]`, the open width, a `::before` panel 8 past the items: `--surface`, `--shadow-lg`,
  radius `--r-card`, a hairline); it closes 250 ms after the pointer leaves, on blur, Escape or a pick.
  Keyboard focus entering the rail peeks too. Never on touch, never changes the stored choice.
- **Motion**: width, padding and border-radius 240 ms `--ease-out`; the indicator re-measures on
  `transitionend`. With reduced motion, everything is instant.

### Tablet (768–1099)

The same desktop frame with the sidebar **closed by default** (unless the person opened it). The
search pill keeps `clamp(240px, 28vw, 440px)`; Files hides its `/` hint from 768 to 999 and lets the
pill shrink. A centred column takes the whole page area when it's narrower than 720 (at 768 with the
rail, the area is 592 wide).

### Phone (< 768)

`@media (max-width: 767px)`: no frame, no top bar, no sidebar (`.frame-edge, .top, .side` are
`display: none`); `body` is `--shell`.

- **Header** (`.mobile-top`): sticky, **transparent** (no band; each control keeps its own surface),
  padding `safe-t + 10` / 16 (`max(16px, safe-r/l)`) / 10, gap 10, so 64 tall. Start: the brand in a pill
  of its own (`.m-logo.pill.panel`: 44 tall, padding-inline 8 16, gap 8, the mark 28, wordmark 18) with
  `margin-inline-end: auto`. End: the app's tools, a round 44 search button (`.m-search.round.panel`,
  icon 20 `--ink-2`; tapping it swaps the brand for the search field, 44 tall), and the avatar (38 in a
  44 target, no caret).
- **Page** (`.page-area`): padding 0 16 (`max(16px, safe)`), bottom `safe-b + 120` (`+ 156` where a
  selection pill can rise above the tab bar), so the last row scrolls clear of the floating bars. The
  page head: padding 10 0 16, title 28.
- **Tab bar** (`.tab-bar.pill.panel`): a **floating** pill, `position: fixed`, 14 from the side edges and
  `safe-b + 14` from the bottom, padding 6, background `color-mix(in oklch, var(--surface) 75%,
  transparent)` (no blur), hairline, `--shadow-md`. Tabs (`.tab`): 50 tall, equal (`flex: 1 1 0`), icon
  22 `--ink-3`; the **open tab** grows to show its label beside the icon (12.5 / 600, padding 0 14, at most
  46 % of the bar; Files 52 %) under the sliding black indicator, icon filled. The first group's places and
  **More** (`DotsThree`); every place when there are five or fewer (`phoneTabs`,
  `apps/auth/web/src/places.ts`). The primary action, if any, is a 64 round black button beside it
  (`.fab`, 14 from the end; the bar then ends 76 earlier).
- **More** (`.more-sheet`): a bottom sheet over a `--scrim`, `--shell`, radius 28 at the top, padding
  0 16 `max(24, safe-b)`; a sticky head 56 tall ("More", 20 / 640, a 36 round close button); each
  group's title (13 / 500 `--ink-3`, 14 above, 8 under, inset 14) over a card (`.more-list.panel`:
  padding 5, gap 2, radius 24) of items 50 tall (icon 22, 15.5 / 520, a chevron `--ink-3`), the open
  place black (`--primary`).
- **A phone on its side** (844 × 390): the core apps keep the desktop frame from 768 wide (the sidebar
  cramps at 390 tall); the adaptive renderer switches to the phone layout under 500 tall too
  (`COMPACT_QUERY`, `packages/sdk/react/src/ui/compact.ts`). See § 10, Known debt.

### The page column and the page head

- **Centred column** (`.page` in OwnWing): `max-width: 720px; margin-inline: auto`, entering with
  `page-in` (320 ms, opacity and 6 up). Settings, account, forms, details and Home all use it. A list that
  is the page's whole subject (the adaptive renderer's `list`/`form`/`detail`) is 760 at most, centred.
- **Full page** (Files' `.page`): no max width; the list card or grid fills the page area between its
  gutters (Files' drive list, Photos' grid, Calendar's month).
- **Page head** (`.page-head`, `NavBar` in `apps/auth/web/src/ui.tsx`): flex, `align-items: flex-end`,
  `space-between`, gap 12 24, padding 18 0 24 (phones 10 0 16). Text: an optional back link (14 / 560
  `--ink-3`, a pill hover), the **title** (`.page-title`: 34 / 650, −0.03em, line height 1.12; 28 on
  phones), the **tagline** (`.page-sub`: 8 under, 15 / 1.5, `--ink-2`, at most 70ch). Tools at the end
  (`.page-tools`, gap 10): 44 tool pills (`.tool-pill`, padding 0 16, 14 / 560 `--ink-2`) and segmented
  controls. The title sits on the column's edge, not the shell's.

## 3. Colour

Tokens in every app's stylesheet: light on `:root`, then `@media (prefers-color-scheme: dark) {
:root:not([data-theme="light"]) }`, then `:root[data-theme="dark"]` (the person's Appearance, from
OwnWing). Same names everywhere; only the accent block changes.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--canvas` | `oklch(0.925 0.004 300)` | `oklch(0.13 0.004 285)` | behind the shell; brand pages |
| `--shell` | `oklch(0.962 0.003 300)` | `oklch(0.165 0.004 285)` | the shell, the page's background, sheets |
| `--surface` | `oklch(0.996 0.001 300)` | `oklch(0.205 0.005 285)` | pills, cards, menus, the sign-in card |
| `--surface-2` | `oklch(0.955 0.003 300)` | `oklch(0.245 0.005 285)` | hover, input wells, the clear button |
| `--surface-3` | `oklch(0.925 0.004 300)` | `oklch(0.29 0.006 285)` | pressed rows, a switch off, tracks |
| `--line` | `oklch(0.915 0.004 300)` | `oklch(0.285 0.006 285)` | hairlines between rows, menu borders |
| `--line-strong` | `oklch(0.86 0.005 300)` | `oklch(0.36 0.007 285)` | hover and focus borders, scrollbars |
| `--ink` / `--ink-2` / `--ink-3` | `oklch(0.2 …)` / `0.44` / `0.54` (hue 285) | `0.965` / `0.8` / `0.68` | text: primary, secondary (taglines, labels), tertiary (values, footers, placeholders, group titles) |
| `--primary` / `--primary-ink` | `--ink` / `oklch(0.99 0 0)` | `oklch(0.965 …)` / `oklch(0.18 …)` | the black indicator, an app's primary action, toasts |
| `--success` / `--warning` / `--danger` | `oklch(0.62 0.16 150)` / `0.74 0.16 65` / `0.56 0.2 25` | `0.76 …` / `0.8 …` / `0.72 0.17 25` | states; destructive text |
| `--danger-soft` | `oklch(0.95 0.035 25)` | `oklch(0.3 0.07 25)` | an error message's or danger symbol's fill |
| `--scrim` | `oklch(0.15 0.006 285 / 0.32)` | `oklch(0 0 0 / 0.5)` | behind sheets and alerts |

**Surfaces layer** canvas → shell → surface (→ surface-2 on hover / in wells → surface-3 pressed). A
card is `--surface` on `--shell`; a pill of the frame is `.panel`: `--surface` with a hairline border of
`color-mix(in oklch, var(--line) 60%, transparent)`. A sheet is `--shell` (its groups white on it). Never
white on white, never a card on `--canvas` except the brand pages' one card.

**Accents** (`--accent`, `--accent-hover`, `--accent-ink`, `--accent-soft`, `--accent-text`, `--accent-wash`):

| App | `--accent` light / dark | `--accent-text` light / dark | File |
|---|---|---|---|
| OwnWing (and every brand page) | `#1068F0` / `#3D8BFF` | `#0B5AD6` / `#7FB0FF` | `apps/auth/web/src/styles.css` |
| Files | iris `oklch(0.58 0.19 268)` / `oklch(0.66 0.17 268)` | `oklch(0.5 0.19 268)` / `oklch(0.8 0.12 268)` | `apps/files/web/src/styles/tokens.css` |
| Photos | yellow `oklch(0.86 0.17 95)` (dark ink on it, `--accent-ink` `oklch(0.22 0.03 85)`) | `oklch(0.47 0.12 80)` | `apps/photos/web/src/styles/tokens.css` |
| Notes | `#BF4E0A` | `oklch(0.56 0.17 45)` / `oklch(0.8 0.13 55)` | `apps/notes/web/src/styles/tokens.css` |
| Calendar / Reminders | `#C8282E` / teal `oklch(0.55 0.1 180)` (`html[data-app]`) | `oklch(0.55 0.2 27)` / `oklch(0.5 0.09 180)` | `apps/calendar/web/src/styles/tokens.css` |
| Contacts | slate `oklch(0.52 0.045 262)` / `oklch(0.56 …)` | `oklch(0.48 0.045 262)` / `oklch(0.8 0.04 262)` | `apps/contacts/web/src/styles/tokens.css` |
| An extension | its manifest `color` (set by the renderer) | computed for 4.5:1 (tokens.md § The accent as text) | `packages/sdk/react/src/styles/ui.css` |

Fills (buttons, switches, the avatar, chips) take `--accent`; text and glyphs on grey or dark take
`--accent-text`; selection and soft fills `--accent-soft`; focus rings around inputs `--accent-wash`
(4 px). `--brand-gradient` (`#4A94FF` → `#1060F0`) is the OwnWing tile's only.

**Shadows** (tinted, never pure black in light): `--shadow-sm` (a selected segment, a floating button),
`--shadow-md` (a focused search pill, a hovered card, the tab bar), `--shadow-lg` (menus, the peek,
sheets, alerts, the sign-in card), `--shadow-ind` (the black indicator and black buttons). Cards in a
grouped list have none.

## 4. Type

One family on the web: **Geist** (`@fontsource-variable/geist`, imported in each app's `main.tsx`), with
**Noto Sans Arabic** (`@fontsource-variable/noto-sans-arabic`) for Arabic script:
`--font: "Geist Variable", "Noto Sans Arabic Variable", ui-sans-serif, system-ui, sans-serif`. Base:
`body { font: 400 15px/1.5 var(--font); font-optical-sizing: auto; -webkit-font-smoothing: antialiased }`;
headings `text-wrap: balance`, −0.015em. Numbers that change (times, counts, sizes) are
`font-variant-numeric: tabular-nums` (`.num`, `.figures`). Inputs are 16 px on touch screens (no zoom).

| Role | Size / weight | Line height, tracking | Colour | Class |
|---|---|---|---|---|
| Home greeting | 44, 400 then 700 | 1.05, −0.014em | `--ink` | `.home-title` |
| Page title | 34 / 650 (phones 28) | 1.12, −0.03em | `--ink` | `.page-title` |
| Brand page title | 30 / 650 | 1.15, −0.03em | `--ink` | `.brand-head .large-title` |
| Title 2 (a hero's name) | 24 / 650 | 1.25, −0.025em | `--ink` | `.title-2` |
| Section title (Home, Files' home) | 20 / 700 (Files 640) | −0.015em | `--ink` | `.home-section-title`, `.section-head h2` |
| Wordmark | 19 / 700 (phones 18) | 1, −0.03em | `--ink` | `.wordmark` |
| Sheet / alert title | 17 / 640 | — | `--ink` | `.sheet > header h2`, `.alert h2` |
| Headline | 16 / 600 | 1.3 | `--ink` | `.headline`, a row's `strong` |
| Button | 15.5 / 600 | — | per button | `.btn` |
| Body, row title | 15 / 500 (rows), 15.5 (`.body`) | 1.5 | `--ink` | `.row`, `.body` |
| Tagline | 15 / 400 | 1.5, max 70ch | `--ink-2` | `.page-sub` |
| Sidebar item, menu item, search input | 14.5 / 520 · 500 · 400 | — | `--ink-2` · `--ink` | `.side-item`, `.menu-item`, `.search-pill input` |
| User name | 14 / 600 | 1.25 | `--ink` | `.user-name` |
| Group title, field label | 13 / 500 | 1.3 | `--ink-3` · `--ink-2` | `.group-head`, `.field > label` |
| Footer, footnote, row subtitle, help | 13 / 400 | 1.4 (subtitle 1.35) | `--ink-3` | `.group-foot`, `.footnote`, `.row .sub`, `.hint` |
| Caption, handle, search group | 12.5 / 400–600 | 1.33 | `--ink-3` | `.caption`, `.user-handle`, `.search-group` |
| Tab label | 12.5 / 600 | — | `--primary-ink` (open) | `.tab-label` |
| Key hint | 11.5 / 600 | 1 | `--ink-3` on `--surface-2` | `kbd` |

## 5. Spacing, radii, elevation, motion

The values live in [tokens.md](tokens.md): the spacing scale (`--space-xxs` 2 … `--space-xxl` 32),
§ Pages, § Groups, § Cards and grids, § Controls, § The segmented control, § Floating bars. Radii:
`--r-control` 14 (buttons, wells), `--r-card` 24 (cards, the sidebar's groups), `--r-sheet` 28,
`--r-shell` 34, `--r-pill` 999; menus 20, menu items 12, icon chips 8 (Files 7), alerts 22. Motion:
`--ease-out` `cubic-bezier(0.23, 1, 0.32, 1)` for most things (150–320 ms), `--ease-in-out`
`cubic-bezier(0.77, 0, 0.175, 1)` for the sliding indicator (420 ms), `--ease-drawer`
`cubic-bezier(0.32, 0.72, 0, 1)` for sheets and switches; press `scale: 0.97` (`.pressable`), 0.98 for
`.btn`; everything off under `prefers-reduced-motion` (`animation-duration: .001ms`).

## 6. Component recipes

Each light and dark from the same tokens; "OwnWing" means `apps/auth/web/src/styles.css`, "Files"
means `apps/files/web/src/styles/app.css`.

### The grouped list (`Group`, `Row` in `apps/auth/web/src/ui.tsx`)

- **Group** (`section.group`): grid, gap 8; 28 between groups (`.group + .group`). Title
  (`h2.group-head`): 13 / 500 `--ink-3`, inset 16. Footer (`p.group-foot`): 13 / 1.4 `--ink-3`, inset 16;
  `.ok` green, `.error` red.
- **Card** (`ul.cells`): `--surface`, hairline border (`--line` at 60 %), radius 24, `overflow: hidden`,
  no shadow. Hairlines between rows (`li + li::before`): 1 px `--line`, inset 16 from the start, 57
  past a chip (`li.with-chip`), 64 past an avatar.
- **Row** (`.row`): flex, gap 12, min 52 (68 `.tall` with a subtitle), padding 8 16, 15 / 500. Lead: a
  chip, an avatar or a mark; text (`.text`: title, then `.sub` 13 `--ink-3` 1 under); `.value` at the end
  (`--ink-3`, at most 40 %, ellipsis); a chevron (16, `--ink-3`) when it opens a page, an arrow ↗ when it
  leaves the app; a switch or picker where the chevron would be. States: hover `--surface-2` (links and
  buttons only), pressed `--surface-3`, disabled `--ink-3`. Variants: `.action` (accent text), `.danger`
  (red text, alone in the last group), `.center`, `.empty` (`--ink-3` 14.5).
- **Icon chip** (`.chip`, Files `.icon-chip`): 29 square, radius 8 (Files 7), a white glyph on a vertical
  gradient of one hue: blue `#4A94FF → #1060F0`, green `#5EDB95 → #1FA35C`, indigo `#8A93FF → #4B57F0`,
  cyan `#6FD8FF → #0A96E0`, red `#FF7A66 → #E8382B`, gray `#A1A1A6 → #7C7C80`. `.big` 40 / radius 11.

### Buttons

| Kind | Where OwnWing speaks (OwnWing, brand pages) | Inside an app (Files, Photos, Notes, Calendar, Contacts) |
|---|---|---|
| Primary | `.btn.primary`: min 50, padding 0 20, radius 14, 15.5 / 600, `--accent` fill, `--accent-ink`, glow `0 8px 20px -10px` accent; hover `--accent-hover` | `.btn.pill.primary`: 44 tall, padding 0 18, pill, 14.5 / 600, **black** `--primary`, `--shadow-ind`; hover `--primary-hover` |
| Secondary | `.btn`: `--surface`, hairline `--line`, `--ink`; hover border `--line-strong`. `.btn.gray`: `--surface-2`, no border | `.btn.pill`: the same, 44 tall |
| Plain | `.text-btn`: min 44, padding 0 14, pill, `--accent-text` 15 / 560; hover the accent at 9 %; `.bold` 650 | `.icon-btn` 36 round `--ink-2` (hover `--surface-2`), `.tool-pill` 44 |
| Destructive | `.text-btn.danger`, `.row.danger` (red text), the alert's red button | `.btn.pill.danger` (red fill, white), `.btn.pill.danger-soft` (`--danger-soft`, red text) |
| Small | `.btn.small`: 32, padding 0 14, pill, 13.5 | `.btn.pill.small` |

Pressed: `scale: 0.98` (`.btn`) / 0.97 (`.pressable`). Disabled: opacity 0.45; a disabled primary is
`--surface-3` with `--ink-3` text and no glow. Focus: `:focus-visible` 2 px outline in `--accent`
(Files `--accent-text`), offset 2, radius 8. A busy button keeps its size and shows the spinner.

### The segmented control

Inside an app's frame (`.seg` in Files and its siblings): a `.panel` pill 44 tall, padding 4, equal
segments (`grid-auto-columns: 1fr`), buttons 34 tall, padding 0 12, pill, labels centred, `--ink-3`;
the selected one black (`.on`: `--primary` / `--primary-ink`). Photos' `.seg`: `--surface-2` track, 32
buttons (a 40 track). Measures and the adaptive renderer's version: tokens.md § The segmented control.

### The search field

Top bar (`.search-pill.pill.panel`, `SearchPill` in `apps/auth/web/src/search.tsx`): 56 tall,
`clamp(240px, 28vw, 440px)`, padding 0 18, gap 10, magnifier 18 `--ink-3`, input 14.5, a placeholder
saying what is searched ("Search your drive", "Search settings, apps and people"), the `/` key hint
(`kbd`) at the end, a 26 round clear button (`--surface-2`) once there's text; `/` focuses, Escape
clears and leaves. Focus: border `--line-strong`, `--shadow-md`. Results drop under it (`.search-pop`:
radius 20, padding 6, `--shadow-lg`, at most `min(60dvh, 520)`): group titles 12.5 / 600 `--ink-3`, hits
min 48, radius 14, a 28 chip or thumb, title 14.5 / 540, subtitle 12.5; the keyboard's hit
`--surface-2`. Home's own field (`.home-search`): 48 tall, full width, input 16.

### Tabs

An app's places are its sidebar and the phone's tab bar (§ 2), never a tab strip in the page. Views of
one page (List / Grid, Week / Month) are a segmented control in the page head's tools.

### Cards

- **Home's cards** (`.home-card`): `--surface`, radius 22, padding 14, no border; hover lifts 2 with
  `--shadow-md` (fine pointers only); press 0.97. Next: the accent fill, white text. home.md has the bento.
- **Content cards** (Files' `.card-item`): `.panel`, radius 20, padding 6, a cover radius 14; hover
  `--shadow-md`; selected: border `--accent`, `0 0 0 2px var(--accent-wash)`, `--accent-soft`.
- **A list card** (Files' `.list-card`): `.panel`, radius 24, padding 0 6 6, a sticky 40 header row
  (12.5 / 600 `--ink-3`); rows 52 (phones 56), radius 16, hover the surface at 70 %, selected
  `--accent-soft`.
- **A stat card**: radius 24, padding 20 (phones) / 24 (tokens.md § Cards and grids).

### Dialogs and sheets

- **Sheet** (OwnWing's `Sheet`, `.scrim` + `.sheet`): scrim `--scrim` (fade 200 ms); the sheet
  `--shell`, at most 560 wide and `min(92dvh, 900)` tall, padding 0 16 `max(24, safe-b)`, `--shadow-lg`;
  from the bottom on phones (radius 28 at the top, in with `up` 320 ms `--ease-drawer`), centred with
  radius 28 from 700 px. Head: sticky, 60 tall, three columns: Cancel (`.text-btn`), the title (17 /
  640, centred), the action (bold text button). Its content is grouped lists on the grey.
- **Alert** (`useConfirm`, `.alert`): 320 wide, radius 22, `--surface`, hairline, `--shadow-lg`, centred,
  `pop` 240 ms; text 22 18 16 (title 17 / 640, message 13.5 / 1.45 `--ink-2`); two buttons side by side
  (44, radius 14, `--surface-2`; the destructive one red with white text). Never `window.confirm`.
- Files' dialogs (`.sheet.panel`): centred, `min(440px, 100vw − 32)` (`.wide` 600), padding 24, radius 28;
  title 20 / 640, actions at the end (gap 10); on phones it floats 12 above the bottom edge.

### Menus

§ 2 The avatar and the account menu: the same `.menu` for context and "…" menus (Files: Radix,
`menu-pop` in, `menu-out` 120 ms). A label (`.menu-label`: 12.5 / 600 `--ink-3`), shortcuts in `kbd` at
the end, a check column 18, a note under a hairline.

### Toasts

Files (Sonner, `bottom-center`, 24 above the bottom, 96 on phones above the tab bar): a black pill
(`.toast`: `--primary`, `--primary-ink`, radius 20, 14 / 500 / 1.4, `--shadow-lg`), an action as an
inverted 30 pill (Undo). OwnWing shows results inline instead (`.message`: 14 / 1.4, radius 14,
padding 10 14; `.error` `--danger-soft`, `.ok` the success at 14 %), or as a group footer.

### Empty and loading states

- **Empty** (Files' `.empty`): centred, padding 56 24, radius 24, a 1.5 dashed `--line-strong` border;
  art 64, radius 20, `--accent-soft` with an `--accent-text` glyph; title 18 / 640; one sentence (max
  46ch, `--ink-2`); actions (gap 10) under it. In a grouped list: a `.row.empty` ("No devices yet").
- **Loading a page**: OwnWing's activity indicator (`Spinner`: eight spokes stepping round, 0.8 s
  `steps(8)`, 20, `--ink-3`) in the waiting view, one sentence; lists show skeleton rows (Files'
  `.skeleton-list`: 52 rows, a 36 glyph radius 11, 12 tall lines radius 6 on `--surface-2`, pulsing
  1.4 s). Never a blank page, never a raw spinner in a corner.

### Forms and fields

- **A field on its own** (OwnWing's `.field` + `.input`): the label above (13 / 500 `--ink-2`,
  inset 4), 6 to the well: 50 min, padding 0 16, radius 14, `--surface-2`, a transparent border; the
  input 16, placeholder `--ink-3`. Focus: border `--accent`, background `--surface`, a 4 px
  `--accent-wash` ring. Help or error 13 under it (`.hint`, `.message.error`).
- **A field in a row** (`FieldRow`, `.row input.inline`): the label at the start, the value at the end
  (`text-align: end`, 15), no well; a number 72 wide with its unit (`--ink-3`).
- **A picker in a row** (`Picker`, `.picker`): the value in `--ink-3` with up-down chevrons over a
  native `select`.
- A form's submit is the page's primary button (full width in a brand card, at the end of the page head
  or under the last group elsewhere).

### Switches and badges

- **Switch** (`Toggle`, `.switch`): iOS's 51 × 31, off `--surface-3`, on `--accent`; a 27 white thumb
  with a soft shadow, 20 of travel (mirrored in RTL), 250 ms `--ease-drawer`; disabled 0.4.
- **Count on a sidebar item** (Photos' `.side-count`): 22 tall, min 22, padding 0 7, pill, `--danger`
  fill, white 11.5 / 700, at the item's end; on the rail a 17 corner badge.
- **Status dot** (`.dot`): 8 round; `.ok` success, `.warn` warning, `.off` danger, `.admin` accent.
- **Filter chips** (Files' `.chip`): 34 tall pill, padding 0 14, `--surface` with `--line`, 13.5 / 540
  `--ink-2`; on: black.

## 7. Responsive rules

- **768** is the one layout breakpoint (`max-width: 767px` / `min-width: 768px`): below it the phone
  header, floating tab bar and More; from it the framed desktop with top bar and sidebar.
- **1100** only decides the sidebar's **default** (open from 1100, a rail below); the person's choice
  wins at any width.
- **600** is Home's columns (two app cards a row under it, three from it); **700** is where OwnWing
  ID's sheets stop being bottom sheets.
- **Touch targets** are 44 × 44 at least (rows 52, buttons 44–50, the header's controls 44, tabs 50).
  An icon smaller than its target gets padding, not a smaller target.
- **Safe areas**: the viewport meta has `viewport-fit=cover`; the header pads `safe-t`, the sides
  `max(16px, safe-l / safe-r)`, the tab bar and sheets `safe-b` (`--safe-t`, `--safe-b`, `--safe-l`,
  `--safe-r`).
- **Never**: horizontal scroll of the page (`body { overflow-x: hidden }`, `min-width: 0` on flex
  children, ellipsis on one-line labels), a fixed-width column pinned to the start with empty space at
  the end, a control under 44, content under a floating bar, a second gutter (a list inside a column
  takes the column's edge), a band behind the phone's header or tab bar, hover-only actions on touch
  (`@media (pointer: coarse)` shows them).
- **Right to left** (Arabic, Persian, Uyghur): logical properties only (`inset-inline-*`,
  `padding-inline`, `margin-inline`), so the sidebar, brand pill and search swap sides by themselves;
  arrows and the sidebar icons mirror (`[dir="rtl"] … { transform: scaleX(-1) }`), the switch's thumb
  travels the other way; `@username` and code stay LTR (`<bdi dir="ltr">`).

## 8. Iconography and marks

Every app mark, icon chip, launcher icon and favicon: the `ownwing-icons` skill and
`docs/brand/README.md`. In the frame: the app's mark in colour (30 in the brand pill, 28 on phones);
interface icons are Phosphor-style 20 (sidebar), 22 (tab bar), 17 (menus), 18 (search), regular, filled
for the open place; never emoji in the frame.

## 9. Before it's done

Do every step; a step you can't do is said in your report, not skipped.

1. **Build** the page and run it on throwaway data: OwnWing drawn on fixtures
   (`apps/auth/web/scripts/home-shots.mjs`, after `npm run build`; other pages the same way with
   `/api/*` answered from fixtures), Files (`apps/files/scripts/dev-server.sh` with
   `apps/files/scripts/seed-demo.mjs`, then `apps/files/web/scripts/shots.mjs`), an extension or the
   renderer (`./ownwing ext preview <id>`, `http://127.0.0.1:8788/`).
2. **Screenshot** with Playwright at **375, 768 and 1280** px, light and dark (`colorScheme`), with
   `reducedMotion: "reduce"` or after the entrance; also the sidebar closed (`localStorage
   ownwing-sidebar = closed` in an init script), the More sheet, the account menu, and **Arabic**
   (the app's stored language, e.g. OwnWing's `hid-locale` = `ar`; an account locale in `/api/me`
   wins over it). Read every image.
3. **Put each beside the reference** at the same width and scheme: OwnWing's General or Your account
   for a settings-like page, Files' My Drive for a content page. They must line up: the brand pill
   (248 × 56 at 16/16 from the shell), the first place's top (102), the title's baseline, the groups'
   rhythm, the user pill at the foot.
4. **Check the shell**: the brand pill (mark in colour, wordmark, toggle), the places in cards with the
   black indicator, the user pill at the foot, search last at the top end, nothing in the top bar that
   is navigation.
5. **Check centring and spacing**: a column page is centred in the page area (equal space on both sides
   at 1280; re-centred with the rail); a full page fills it; tokens.md's spacing checklist (SKILL.md
   § The spacing checklist) passes.
6. **Check the phone**: the transparent header (brand pill, round search, avatar), the floating tab bar
   (14 from the edges, the open tab labelled, More with the rest), the last row clear of it, nothing
   wider than 375, every target 44.
7. **Check RTL**: the frame mirrored, arrows turned, no clipped Arabic, `@username` still readable.
8. **Fix** what differs in the shared component or token (the app's shell, the renderer's CSS), never
   with one-off padding on a screen; then shoot again.

## 10. The same look on the iPhone and Android

The same places, groups, rows, words and order on every system, each in its own language. The iPhone
is SwiftUI (`ownwing-ios`): `NavigationStack` with large titles, `List`/`Form` `.insetGrouped`,
OwnWingUI's `Palette`, `IconChip`, `SegmentedPicker` (`clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/Theme.swift`),
the system font, `.tint` of the accent, a native tab bar. Android is Material 3 Expressive
(`ownwing-android`): its own shapes, circle marks, segmented lists, `OwnWingGroup` / `OwnWingRow` and
`Space` in `clients/android/app/src/main/java/app/ownwing/ui/Theme.kt`, the theme's `primary` for the
accent. Neither copies the web's colours or pills; all three are compared side by side (home.md § Look
at it).

## 11. The Mac: a first-party Mac app

**The full rules, sourced from Apple's macOS HIG and WWDC25: [macos.md](macos.md).** This section is their summary
and the shared levers. The Mac app (decision 0018) draws every screen from the iPhone's SwiftUI, so this is how
those screens become a Mac app: the same places, groups, rows and words, laid out the way Finder, Mail, Notes, Photos, Calendar,
Contacts, Reminders and System Settings lay them out (Apple's Human Interface Guidelines for macOS). Never the
iPhone's measures stretched across a window. Where a screen must differ, it says so with `Platform.isMac` /
`#if os(macOS)` or a shared lever below, never by degrading the iPhone.

**The shared levers** (OwnWingUI; use them before writing a Mac branch in a screen):

| Lever | iPhone | Mac |
|---|---|---|
| `Metrics.type(n)` around every literal size (`.system(size: Metrics.type(15))`) | n | Apple's mapping: ×0.77 from 13 up (17 → 13, 15 → 11.5, 22 → 17, 34 → 26), 10 for 10–12, smaller stays |
| Text styles (`.body`, `.headline`, `.subheadline`, `.caption`, `.title`) | iOS sizes | the Mac's own (body 13, headline 13 semibold, subheadline 11, title 22, largeTitle 26): prefer them |
| `GroupedList { Section … }` | `List` `.insetGrouped` | `Form` `.formStyle(.grouped)`: System Settings' boxed groups |
| `Metrics.cardRadius / cardPadding / gap / controlRadius / gutter / controlHeight` | 24 / 20 / 16 / 14 / 16 / 50 | 12 / 14 / 12 / 6 / 20 / 28 |
| `SegmentedPicker` | OwnWing's 40 pt capsule | the system's segmented control (22 pt) |
| `Platform.swift` shims | the iPhone's modifiers | a Mac window's: inline titles, a large sheet for a full-screen cover, toolbar placements |

**The window.**
- **Sidebar**: the system's source list (`List` `.listStyle(.sidebar)`; its row size follows the person's
  Sidebar icon size setting, never forced), 220 wide, section headers in the system's small secondary style
  ("Workspace", "More apps"), the selection the system's accent capsule, floating as Liquid Glass over the
  content (`glassEffect`; never an `NSVisualEffectView` sidebar material, which blocks the glass). Hidden and
  shown with the toolbar's sidebar button and View › Hide Sidebar (⌃⌘S).
- **Toolbar**: the unified title-bar toolbar. The place's title at its leading edge (`navigationTitle`, under
  15 characters, a `navigationSubtitle` for a count or a path); items are borderless symbols the system groups
  on glass (at most three groups, `ToolbarSpacer` between them, labels in the system colour, not a module's
  accent; one prominent primary action last); every item also a menu command; search is the toolbar's field at the trailing end
  (`.searchable(placement: .toolbar)`; Home's search across the apps is that field on the Mac). An app's tabs
  sit in the toolbar's centre as a segmented control (`TabView`), never a bar along the bottom.
- **No floating bars over content**: an accessory or a selection bar is a bar along the window's bottom edge
  (`safeAreaInset`), 8 inside, the system's material.

**Content.**
- **Margins**: 20 from the window's edges and between unrelated groups, 8 between related controls, 12
  between a label and its control. A centred column (Home, Settings panes) is at most 720 wide.
- **Lists**: a list of things (files, contacts, reminders, notes) is the Mac's list, full width, no inset
  cards: single-line rows 28 pt (a 16–20 pt icon), two-line rows 40–44 pt (13 pt title, 11 pt secondary),
  separators inset to the text, the selection the system's (a list that selects uses `List(selection:)`).
  A section header is 11 pt semibold secondary, never a 17 pt title. A list never sits under the toolbar:
  its first row and its header start below it, nothing clipped.
- **Settings-like screens** are `GroupedList` (a grouped `Form`): a row is 13 pt with its control at the
  trailing edge (a switch `.toggleStyle(.switch)` `.controlSize(.small)`, a pop-up `Picker`, a value in
  secondary text), an `IconChip` of 20 pt; a footer is 11 pt secondary under its box.
- **Controls**: the Mac's sizes. Buttons are push buttons (`.bordered`, `.borderedProminent` for the one
  default action, `.controlSize(.regular)` or `.large` for a page's main action, 28 pt at most); fields are
  the Mac's (`.textFieldStyle(.roundedBorder)` in forms, or the screen's own well at `Metrics.controlHeight`);
  nothing is 50 pt tall.
- **Type**: 13 body, 11 secondary, 10 small; titles 17 (a section in content), 22 (a page), 26 (a hero such
  as Home's greeting is the one exception, larger). Never the iPhone's 15–17 pt for body text.
- **Cards** (Home's bento and app cards): radius 12, 14 inside, 12 apart.
- **Sheets**: the Mac's sheets, 420–560 wide for a form, the content's height, 20 inside; Cancel and the
  default action at the bottom trailing (`.cancellationAction`, `.confirmationAction`, Return and Escape); a
  full-screen thing (the photo viewer) is a large sheet (`macCover()`, 820 × 600 at least).
- **Popovers and menus**: the system's; menus never hold more than a screen's worth of items.
- **Empty states**: `ContentUnavailableView` (or `MessageView`) centred in the content area, 13 pt.
- **Hover, focus, keyboard**: rows and buttons show the system's hover and focus ring; Return opens,
  Delete removes (with Undo), ⌘F searches, arrows move in lists and the viewer, Escape closes.
- **Light and dark** follow the person's choice (Settings › Appearance); the content background is the
  window's (`Palette.bg` maps to the Mac's window background), the sidebar's its vibrancy.
- **Window sizes**: the main window opens at 1180 × 780 and works down to 900 × 600 (its minimum 760 × 520):
  nothing clipped, a toolbar's items collapse into its overflow, a list's header never under the toolbar.

**Settings** is a macOS Settings window (OwnWing › Settings…, ⌘,), toolbar panes in the iPhone's order:
Account (your card, sign-in and security, Sign Out), Apps, General (appearance, language, animations; this
Mac), People (admins), Server; each pane a `GroupedList` that pushes the iPhone's own pages.

**Look at it**: `tools/scripts/agent/mac.sh mac-shot --route <route> [--dark]`, at the default size and with
`OWNWING_DEV_WINDOW=900x600`, beside the matching Apple app (Files ↔ Finder's list, Notes ↔ Notes, Photos ↔
Photos, Calendar ↔ Calendar, Contacts ↔ Contacts, Reminders ↔ Reminders, Settings ↔ System Settings).

## Known debt (2026-12-06)

Where the running code disagrees with this guide or with itself; fix toward the guide.

- **The adaptive renderer** (`packages/sdk/react/src/styles/ui.css`, `packages/sdk/react/src/ui/app.tsx`)
  doesn't draw the shell: its brand is a pill without the toggle, there is no sidebar (an extension's
  tabs are a 220 side list inside the page, `.ow-tablist`), the avatar is a 56 circle in the top bar,
  the page body is 17 px / 1.4, the phone's tab bar is a full-width band with stacked 11 px labels and a
  top border, the phone's header has a band and no search, toasts drop from the top, the segmented
  control has a 2 inset and radius 10, the spinner is a ring. Its columns are 760 centred inside the
  tab panel, beside a wide empty tab list.
- **Photos' settings groups**: 7 apart instead of 8 (`.settings-page`). (Every settings column is centred
  since 2026-12-06: `.settings`, `.settings-page` with `margin-inline: auto`, as OwnWing's `.page`.)
- **Page-area start gutter**: 32 after the sidebar in OwnWing, 22 in the others; Photos' end gutter
  62 (48 elsewhere).
- **Phone tab bar**: Files lists every place (nine icons at 375, no More); OwnWing uses the first
  group and More. Photos' bar is 64 tall with 48 tabs, 12 from the edges, at most 448 wide; ID's and
  Files' are 62 with 50 tabs, 14 from the edges, full width.
- **Files' sidebar** has no group titles, and at 900 px tall its user pill falls off the bottom (the
  places don't scroll as OwnWing's `.side-places` do).
- **Buttons and fields**: OwnWing's `.field` is a label over a `--surface-2` well; Files' `.field`
  is the input itself (50, radius 16, a `--line-strong` border on `--surface`).
- **Brand pages**: OwnWing's are Geist on the oklch tokens (card radius 28, button radius 14); the
  apps' own (`.ow-moment` in each app's `app.css`, the servers' page.rs) are the system font on
  Apple's palette (card radius 12, button radius 12).
- **A short window** (844 × 390): the core apps keep the desktop frame, so the sidebar is cut; the
  renderer gives it the phone layout.
- **Spinners**: OwnWing's spokes, Files' 14 ring, the renderer's 22 accent ring.
