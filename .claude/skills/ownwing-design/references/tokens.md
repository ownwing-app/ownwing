# OwnWing's design tokens

Read when choosing a colour, radius, spacing, type size or motion for any OwnWing screen.

## Web: the shell's tokens (every app, OwnWing ID included)

Each app defines them as CSS variables in its own stylesheet (light, then `prefers-color-scheme:
dark`, then its theme switch): `apps/files/web/src/styles/tokens.css` is the reference; OwnWing ID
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
| `accent` (+ `-hover`, `-ink`, `-soft`, `-text`) | the app's: OwnWing blue `#1068F0` in OwnWing ID | buttons, links, toggles on, focus, the avatar |

**The accent as text** (`--accent-text`; iPhone `Palette.accentText`, `Color.accentText`, a module's `accentText`; Android: the theme's `primary`, a tonal role that is readable by construction): a mid-tone accent is under 4.5:1 as text on a dark surface (and on the grouped grey), so links, tinted labels and icon glyphs use the text variant, fills (buttons, chip fills, switches) keep the accent. For an accent that is only a manifest colour (adaptive extensions) the variant is computed: same hue and chroma, OKLCH lightness moved until 4.5:1 on the dimmest surface of the mode (`AccentText` in OwnWingCore; Android has no such helper: its tonal scheme guarantees the contrast; test: `AccentTextTests`).
| `danger`, `success`, `warning` | oklch reds, greens, oranges | states; destructive rows are red text |

Dark: the same names (`canvas` `oklch(0.13 …)`, `shell` `0.165`, `surface` `0.205`, …); the blue is
`#3D8BFF`. `brand-gradient` (`#4A94FF` → `#1060F0`) is for the OwnWing tile only, never a page.

- **Type**: Geist (`@fontsource-variable/geist`, with `@fontsource-variable/noto-sans-arabic` for
  Arabic), `--font: "Geist Variable", "Noto Sans Arabic Variable", ui-sans-serif, system-ui,
  sans-serif`. Page titles 34–40 px / 700, −0.03 em; group titles 13 px sentence case `ink-3`;
  rows 15 px; footers 13 px.
- **Radii**: `r-control` 14, `r-card` 24, `r-sheet` 28, `r-shell` 34, pills 999; icon chips 7 at
  29 px; app tiles 22.5 % of their size.
- **Shadows**: `shadow-sm`, `shadow-md` (a focused search pill), `shadow-lg` (menus, the sidebar's
  peek, sheets), `shadow-ind` (the black indicator); none on cards in a grouped list.
- **Motion**: `ease-out` `cubic-bezier(0.23, 1, 0.32, 1)`, 150–300 ms; none with reduced motion.
- **Spacing** on a 4/8 grid; page gutters 16 (phone) / 24–32 (web).

## iPhone: OwnWingUI `Palette`

Apple's system palette in `Color(light:dark:)`: grouped background `#F2F2F7` / `#000000`, cards
`#FFFFFF` / `#1C1C1E`, labels in three strengths, separators, the OwnWing blue accent, SF Pro (the
system font, Dynamic Type). The iPhone draws the same places, groups, rows and words as the web
in native controls; it doesn't copy the web's colours.
