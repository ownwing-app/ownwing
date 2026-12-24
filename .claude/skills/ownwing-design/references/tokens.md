# Tokens

Read when choosing a colour, radius, distance, type size or motion. **`docs/brand/system/tokens.mjs` holds
every value** and refuses a pair that fails contrast (`node docs/brand/system/tokens.mjs`); `assets.mjs` writes
them for each system:

| System | File | Use |
|---|---|---|
| Web | `apps/<app>/web/src/styles/tokens.css` (OwnWing: `apps/auth/web/src/tokens.css`) | `var(--name)`, light and dark in one value |
| iPhone | OwnWingUI's generated palette | `Palette.name`, a module's room colours |
| Android | the generated colours in `app.ownwing.ui` | the theme's roles |

## Colour

| Token | Is |
|---|---|
| `ground`, `surface`, `well` | the page's ground, the sheet, something set into it |
| `line`, `line-strong`, `edge` | a hairline, a stronger one, a control's outline (3:1) |
| `ink`, `ink-2`, `ink-3`, `on-ink` | text in three strengths; text on ink |
| `bar`, `on-bar` | the phone's floating bar |
| `accent`, `accent-ink`, `accent-text`, `accent-soft`, `accent-wash` | the app's paint (the main button, what is chosen), text on it, it as text, the wall behind the frame and soft fills |
| `piece` | the app's bright colour, the same in both themes, ink on it |
| `paint`, `on-paint`, `blue-text`, `blue-soft` | OwnWing's own blue, wherever an app speaks for OwnWing |
| `gold`, `gold-soft` | a key, a light, a door, the one thing that matters |
| `danger`, `success` (`-soft`) | what failed or deletes; what is well: always with a word |
| `focus`, `scrim`, `dark…` | the focus ring; behind a sheet; the dark room of a viewer |

The app colours and the reserved ones for new apps: the book's *Colour* and *Adding to the system*. On a
paint the text is ink by day and white by night; only blue carries white in both.

## Radii, shadow

`r-tile` 10 (a thumbnail), `r-control` 14 (a field, a small tile), `r-card` 20, `r-sheet` 28, `r-pill`. One shadow,
`shadow-float`: menus, dialogs, floating bars.

## Motion

`--spring` for `--spring-t` for what lands (a piece, a sheet, the drop in the bar), `--ease-out` 120–240 ms for the
rest, a press is scale 0.97. The wall never moves. Reduced motion: only opacity.

## Spacing and components

One number is the same length everywhere: px, pt, dp.

| `xxs` | `xs` | `sm` | `md` | `lg` | `xl` | `xxl` |
|---|---|---|---|---|---|---|
| 2 | 4 | 8 | 12 | 16 | 24 | 32 |

Web `--space-*`, iPhone `Space.*`, Android `Space.*`.

| What | Rule |
|---|---|
| Page gutter on a phone | 16 inside the sheet, 20 for the title on the wall |
| Row | 56 at least; 14 between its icon, words and value; a hairline from the words' start |
| Group | its title 8 above, its footer 8 under, 24 to the next |
| Buttons | 48 (52 wide ones, 44 small); fields 52 |
| Cards in a grid | gap 10, 12–16 inside, `ground` or a soft fill, no outline |
| Segmented control | a well or a white capsule, 4 around the drop, equal parts; iPhone `SegmentedPicker`, Android `OwnWingSegmented`, never the system's own |
| Floating bar | 14 from the edges and the safe area; the page keeps its height free; tabs 52, the open one shows its word |
