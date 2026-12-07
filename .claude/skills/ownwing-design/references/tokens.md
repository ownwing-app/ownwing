# OwnWing's design tokens

Read when choosing a colour, radius, spacing, type size or motion for any OwnWing screen.

## Web: the shell's tokens (every app, OwnWing included)

Each app defines them as CSS variables in its own stylesheet (light, then `prefers-color-scheme:
dark`, then its theme switch): `apps/files/web/src/styles/tokens.css` is the reference; OwnWing
(`apps/auth/web/src/styles.css`), Photos and the extensions use the same names and values,
only the accent changes. Neutrals are oklch greys with a faint violet hue.

| Token | Light | Use |
|---|---|---|
| `canvas` | `oklch(0.925 0.004 300)` | the page behind the shell; the brand pages' background |
| `shell` | `oklch(0.962 0.003 300)` | the rounded frame (radius `r-shell` 34) holding the app |
| `surface` | `oklch(0.996 0.001 300)` | pills, cards, the sidebar's groups, sheets, the sign-in card |
| `surface-2` / `surface-3` | `oklch(0.955 …)` / `oklch(0.925 …)` | hover, inputs, wells |
| `line` / `line-strong` | `oklch(0.915 …)` / `oklch(0.86 …)` | hairlines, pill borders / focus borders |
| `ink` / `ink-2` / `ink-3` | `oklch(0.2 …)` / `0.44` / `0.54` | text in three strengths (`ink-3`: values, footers, placeholders) |
| `primary` / `primary-ink` | `ink` / near white | the black indicator ("where you are"), the primary pill (Files' New) |
| `accent` (+ `-hover`, `-ink`, `-soft`, `-text`) | the app's: OwnWing blue `#1068F0` in OwnWing | buttons, links, toggles on, focus, the avatar |

**The accent as text** (`--accent-text`; iPhone `Palette.accentText`, `Color.accentText`, a module's `accentText`; Android: the theme's `primary`, a tonal role that is readable by construction): a mid-tone accent is under 4.5:1 as text on a dark surface (and on the grouped grey), so links, tinted labels and icon glyphs use the text variant, fills (buttons, chip fills, switches) keep the accent. For an accent that is only a manifest colour (adaptive extensions) the variant is computed: same hue and chroma, OKLCH lightness moved until 4.5:1 on the dimmest surface of the mode (`AccentText` in OwnWingCore; Android has no such helper: its tonal scheme guarantees the contrast; test: `AccentTextTests`).
| `danger`, `success`, `warning` | oklch reds, greens, oranges | states; destructive rows are red text |

Dark: the same names (`canvas` `oklch(0.13 …)`, `shell` `0.165`, `surface` `0.205`, …); the blue is
`#3D8BFF`. `brand-gradient` (`#4A94FF` → `#1060F0`) is for the OwnWing tile only, never a page.

- **Type**: Geist (`@fontsource-variable/geist`, with `@fontsource-variable/noto-sans-arabic` for
  Arabic), `--font: "Geist Variable", "Noto Sans Arabic Variable", ui-sans-serif, system-ui,
  sans-serif`. Page titles 34 px / 650, −0.03 em, line height 1.12 (28 on phones; Home's greeting 44);
  group titles 13 px sentence case `ink-3`; rows 15 px; footers 13 px. Every text role: brand.md § 4.
- **Radii**: `r-control` 14, `r-card` 24, `r-sheet` 28, `r-shell` 34, pills 999; icon chips 7 at
  29 px; app tiles 22.5 % of their size.
- **Shadows**: `shadow-sm`, `shadow-md` (a focused search pill), `shadow-lg` (menus, the sidebar's
  peek, sheets), `shadow-ind` (the black indicator); none on cards in a grouped list.
- **Motion**: `ease-out` `cubic-bezier(0.23, 1, 0.32, 1)`, 150–300 ms; none with reduced motion.
- **Spacing** on a 4/8 grid, named: § Spacing and components.

## iPhone: OwnWingUI `Palette`

Apple's system palette in `Color(light:dark:)`: grouped background `#F2F2F7` / `#000000`, cards
`#FFFFFF` / `#1C1C1E`, labels in three strengths, separators, the OwnWing blue accent, SF Pro (the
system font, Dynamic Type). The iPhone draws the same places, groups, rows and words as the web
in native controls; it doesn't copy the web's colours.

## Spacing and components

Read before you lay out any screen, on any system. One number in this section is the same length
everywhere: px on the web, pt on the iPhone, dp on Android. Use the token, never the bare number: a
value with no token here is the component's own measure, kept in that component.

### The scale

The adaptive UI's spaces (`packages/contracts/ui/README.md` § 3), the only distances between things:

| Name | `xxs` | `xs` | `sm` | `md` | `lg` | `xl` | `xxl` |
|---|---|---|---|---|---|---|---|
| Value | 2 | 4 | 8 | 12 | 16 | 24 | 32 |

- **Web**: `--space-xxs` … `--space-xxl` in every app's tokens (`apps/<app>/web/src/styles/tokens.css`
  for Photos, Files, Notes, Calendar and Contacts; OwnWing's `apps/auth/web/src/styles.css`; the adaptive
  renderer's `packages/sdk/react/src/styles/ui.css`, with its `--gutter` and `--group-gap`).
- **iPhone**: `Space.xxs` … `Space.xxl` in OwnWingUI (`Theme.swift`, beside `Metrics`).
- **Android**: `Space.xxs` … `Space.xxl` in `app.ownwing.ui` (`Theme.kt`, beside `Metrics`).

### Pages

| What | Rule | Token |
|---|---|---|
| Page gutter, phone (< 768) | 16 on both sides; the title, the cards and the groups share one edge | `lg` |
| Page area, web (≥ 768) | starts 32 after the sidebar in OwnWing (22 in Files, Photos, Notes, Calendar, Contacts) and ends 48 before the shell's edge (`frame` + 48; Photos 62); a column (settings 720; the adaptive renderer's list 760, inside its own 28 `--gutter`) is centred in it (`margin-inline: auto`), and its title sits on the column's edge, not the shell's (brand.md § 2) | — |
| A block inside a page's column | no gutter of its own: a list, form or detail nested in a stack takes the stack's edge (never 16 + 28) | — |
| Title | large 34 / 650, −0.03 em, line height 1.12 (28 on phones, Photos 30); inline 22 / 700 | — |
| Tagline (the sentence under a title) | 8 under a large title, 4 under an inline one; 15 px, line height 1.5, at most 70 ch | `sm` / `xs` |
| The page head's end | 24 above the content on the web (≥ 768), 16 on phones, tagline or not | `xl` / `lg` |
| Tagline colour | the secondary text: web `ink-2`, iPhone `.secondary` (`Palette.label2`), Android `onSurfaceVariant` | — |

### Groups (the inset grouped list)

| What | Rule | Token |
|---|---|---|
| Group title | 13 / 500, sentence case, `ink-3`; inset 16 from the card's edge (the row text's edge); 8 above the card | `lg`, `sm` |
| Card | `surface`, radius `r-card` 24 (12 for `plain`/`grouped` styles), no shadow, rows inside | — |
| Footer | 13, line height 1.4, `ink-3` (iPhone `.footnote` `.secondary`, Android `bodySmall` `onSurfaceVariant`); inset 16; 8 under the card | `lg`, `sm` |
| Between groups | 28 from one card (or its footer) to the next group's title | `xl` + `xs` |
| Row | at least 52 tall (68 with a subtitle), padding 8 × 16, 12 between icon, text and value; title 15–15.5, subtitle 13 `ink-3` 1 px under it | `sm` × `lg`, `md` |
| Hairline | between rows, inset 16, past the chip when there is one (16 + 29 + 12 = 57) | — |
| Icon chip | 29 square, radius 7–8, white glyph | — |

The iPhone draws these with `List`/`Form` `.insetGrouped` (the system's own rhythm, which lands on
these values with a 29 pt chip); Android with `OwnWingGroup` and `OwnWingRow` (Material's 56 dp / 72 dp
rows, 16 dp padding: the platform's row, the same group rhythm).

### Cards and grids

| What | Rule | Token |
|---|---|---|
| A content card (a stat, a chart, a hero) | padding 20 on phones, 24 from 768; radius `r-card` 24 | `lg` + `xs` / `xl` |
| Between cards, and between a page's sections | 16 | `lg` |
| Inside a card | a title, then 12 to its content; 4 between a value and its label | `md`, `xs` |

### Controls

| What | Rule | Token |
|---|---|---|
| A page's main button (sign-in, a form's submit, full width) | 50 tall, padding 0 × 20, radius `r-control` 14, 15.5 / 600; iPhone `PrimaryButtonStyle` | padding `lg` + `xs` |
| An inline button (a block's `button`, a toolbar's text button) | a capsule 44 tall, padding 0 × 20, 15.5 / 600; small 32 tall, padding 0 × 14, 14; large 52, padding 0 × 28 | — |
| A capsule beside content (Notes' quick note, a pill) | 36 tall, padding 0 × 16, 15 / 600; iPhone `PillButtonStyle` | `lg` |
| Text button | 44 tall (the touch target), padding 0 × 14, radius pill | — |
| Field (a well) | 50 tall, padding 0 × 16, radius `r-control` 14, `surface-2`; its label above, 13 / 500, 6 above the well; help or error 4 under it, 13 | `lg`, `xs` |
| Field in a row (inline) | the row's 52, the value at the end, no well until focused | — |
| Between controls on one line | 8 | `sm` |

### The segmented control

The picker of 2–5 exclusive choices (Focus / Short break / Long break, Week / Month / Year). Every
system draws the same measures:

| What | Rule |
|---|---|
| Track | 40 tall, fills its container's width, a capsule (radius 20); light `surface-3`, dark the canvas (`oklch(0.13 …)`; iPhone `tertiarySystemFill`). Beside an app's 44 tool pills (its page tools, Photos' density) the track is 44, a `panel` with a hairline: 1 + 4 + a 34 pill |
| Inset | 4 (`xs`) between the track's edge and the selected pill, on all four sides |
| Selected pill | 32 tall, radius 16 = the track's 20 − the inset 4 (concentric, never touching the edge); `surface` (dark `surface-3`), `shadow-sm` in the adaptive UI and on the iPhone; inside an app's web frame, the black indicator (`primary`, label `primary-ink`) |
| Segments | equal widths (the track's inner width ÷ the count: `flex: 1 1 0`, `Modifier.weight(1f)`), whatever the labels' lengths |
| Labels | centred in their segment, horizontally and vertically; 14 / 500 (the selected one 600 in `ink`, the others `ink-2`), padding 0 × 12 (`md`), one line, an ellipsis before they overflow |
| Motion | the pill slides between segments in 200 ms `ease-out`; none with reduced motion |
| Where it sits | under a title: 16 below the tagline (`lg`), 16 above the content |

- **Web**: each app's `.seg` (`apps/<app>/web/src/styles/app.css`, Photos' `.seg` and `.density`) and the
  adaptive renderer's `.ow-segmented` (`packages/sdk/react/src/styles/ui.css`).
- **iPhone**: `SegmentedPicker` in OwnWingUI for every core module and the adaptive renderer, never
  `.pickerStyle(.segmented)` (the system's has a 2 pt inset and can't be told otherwise).
- **Android**: `OwnWingSegmented` (`app.ownwing.ui`), Material 3 Expressive's connected button group, the
  platform's idiom: the same 40 dp height, equal weights, centred `labelLarge` labels with 12 dp padding,
  the connected 2 dp gaps instead of an inset.

### Floating bars and pills

Anything that floats over a page (the phone's tab bar, an accessory such as a timer or a player, an upload or
progress pill, a selection toolbar, a primary action beside the tab bar):

| What | Rule |
|---|---|
| The content under it | never covered: the page reserves the bar's height + its margin + the safe area as bottom padding (web `padding-bottom: calc(<bar height> + <margin> + var(--safe-b))`; iPhone `.safeAreaInset(edge: .bottom)` / `.safeAreaBar`, never an overlay; Android the `Scaffold`'s `innerPadding` or `Modifier.padding(bottom = …)`), so the last row scrolls fully above it |
| Its margin | 12 from the screen's edges and above the safe area (`md`; Photos' tab bar, Files' upload tray); the tab bar of OwnWing and Files and Files' round New sit 14 out; 8 between two floating things (`sm`) |
| Inside | one even inset on every side (8 around 44 pt controls in a 60 tall pill: `sm`), the same gap between its controls (8), the content centred on the bar's axis |
| Controls | at least 44 × 44 tap targets; icons 20 (22 on the phones' tab bars), the same weight and the same colour token on every system (`ink-2`, the active one `primary` or the accent) |
| Numbers | times, counts and progress in tabular numbers (`font-variant-numeric: tabular-nums`, `.monospacedDigit()`, `FontFeature "tnum"`), so the bar doesn't twitch as they change |

### Tabs and pills

| What | Rule |
|---|---|
| Sidebar item / side tab list | 44 tall, padding-inline 12 (Files 11 16), 12 between icon and label, 2 between items, radius pill, in a group card padded 5 (Files 6) |
| Phone tab bar (web) | a floating pill (14 from the edges and above the safe area, padding 6, the surface at 75 %); tabs 50 tall, icon 22; the open tab shows its label (12.5 / 600) beside its icon under the black indicator, the others are icons alone. The iPhone and Android draw their own native tab bars |
| A count on a sidebar item | 22 tall, at least 22 wide, padding 0 × 7, radius pill, `danger` fill, 11.5 / 700 (Photos' `.side-count`); a 17 corner badge on the rail. A toolbar badge (the adaptive renderer) 18 tall, 11 / 650 |
