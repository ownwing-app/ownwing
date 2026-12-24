# The room on the web: its parts

Read when building or changing any web screen: a core app's, OwnWing's own, an extension's, the adaptive
renderer's. Everything named here is in `docs/brand/system/shell.css` (copied into every app); its
comments and rules are the measures. Reference screens: Files (content), OwnWing's Settings (rows).

## 1. How a page is made

```html
<header class="top">…</header> <aside class="side">…</aside> <header class="mobile-top">…</header>
<main class="page-area"><div class="page">
  <div class="page-head">
    <div class="page-head-text"><h1 class="page-title">Photos</h1><p class="page-sub">48 items</p></div>
    <div class="page-tools"><button class="tool-btn">…</button></div>
  </div>
  …the content: it lies on the sheet by itself…
</div></main>
<nav class="tab-bar pill">…</nav>
```

- `html` is the wall (`--accent-soft`, `--ink` on it). The sheet is drawn by `.page-head::after`: a page only writes its head and
  its content. A page without a `.page-head` is wholly a sheet.
- `.page.settings` centres everything but the head in 720.
- What sits inside the sheet and needs a ground of its own uses `--ground` (`.panel` does) or `--well`; there are
  no white cards on a white sheet.
- An app's stylesheet is unlayered, `shell.css` is in layers: the app's rule always wins, so it never needs
  `!important`, and never restates a shared rule.

## 3. Colour

[tokens.md](tokens.md). The app's colour comes in as `--accent` (the paint: the main button, what is chosen), `--accent-ink` (text on it),
`--accent-text` (it as text), `--accent-soft`, `--accent-wash`, `--accent-tick`; OwnWing's own pages have the blue
there. `--piece` is the logo's bright colour in both themes, with ink on it.

## 4. Type

| Role | Font | Size |
|---|---|---|
| Page title | Gabarito 800, −0.035 em | 64 (40 on phones) |
| Section and sheet titles, big numbers | Gabarito 800 | 20–28 |
| Buttons, places, tabs, chips, app names | Gabarito 800 | 14–17 |
| Reading text, rows, fields | Geist 400–600 | 16–17 |
| Values, subtitles, footers | Geist 400, `--ink-2` or `--ink-3` | 14–15 |

`--display` and `--font`; Noto Sans Arabic for Arabic. Never under 13. Numbers that change are tabular.

## 6. Parts

| Part | Classes | Notes |
|---|---|---|
| Buttons | `.btn`, `.primary`, `.danger`, `.danger-soft`, `.wide`, `.small` | One `.primary` a view. A verb |
| Icon buttons | `.icon-btn`, `.more-btn`, `.round`, `.tool-btn` | 44, always named |
| One of a few | `.seg` with `.slide-ind` | 2–5 choices; the drop slides |
| Rows | `.group`, `.group-head`, `.cells`, `.row` (`.text`, `.title`, `.sub`, `.value`, `.chev`, `.danger`), `.group-foot`, `.icon-chip` | Hairlines, no card |
| Fields | `.field` (the input itself, 52), `.search-pill`, `.picker`, `.switch`, `.swatches` | The label above, in words |
| Chips and counts | `.chips .chip`, `.count`, `.meter` | |
| Dialogs, sheets | `.scrim > .sheet` (`.sheet-title`, `.sheet-body`, `.sheet-actions`, `.wide`) | A bottom sheet on phones |
| Menus | `.menu`, `.menu-item`, `.menu-sep` | `--shadow-float` |
| Passing words | `.toast` | One at a time, with Undo when it can |
| Loading | `.skeleton-list`, `.sk-*`, `.spinner` | A skeleton for a list, a ring for a button |
| Empty, finished | `.empty` with `.empty-art` (one bird), a title, a sentence, one button | |

## 7. Responsive

- **768** is the one layout breakpoint: under it the phone's header and tab bar, from it the top row and
  the sidebar. **1100** decides only the sidebar's default (open from there; the person's choice wins).
- 44 × 44 targets; safe areas through `--safe-t/-b/-l/-r`; nothing scrolls the page sideways; a page
  reserves the tab bar's height under it; hover-only actions show on touch.
- Right to left: logical properties only; arrows and the sidebar's icons turn round. The house, a map and a
  drawing keep their direction.

## 9. Before it's done

1. Build it and run it on throwaway data (each app's *See it* line; OwnWing's own pages on fixtures:
   `apps/auth/web/scripts/home-shots.mjs`; an extension: `./ownwing ext preview <id>`).
2. Photograph 390, 820 and 1360, light and dark; the closed sidebar, every menu and sheet the change touches,
   long words, right to left. Read every image.
3. Put it beside Files or OwnWing's Settings at the same width: the top row, the first place, the title and
   the sheet's edge line up.
4. SKILL.md § The checklist. Fix what differs in `shell.css` or the token, then look again.
