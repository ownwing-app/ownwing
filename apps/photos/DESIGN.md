---
name: Photos
description: OwnWing's calm grey console, built around photographs; white pills and cards, black for structure, one accent the owner picks, and a darkroom for the viewer.
colors:
  canvas: "oklch(0.925 0.004 300)"
  shell: "oklch(0.962 0.003 300)"
  surface: "oklch(0.996 0.001 300)"
  surface-2: "oklch(0.955 0.003 300)"
  surface-3: "oklch(0.925 0.004 300)"
  line: "oklch(0.915 0.004 300)"
  line-strong: "oklch(0.86 0.005 300)"
  ink: "oklch(0.2 0.006 285)"
  ink-2: "oklch(0.44 0.008 285)"
  ink-3: "oklch(0.54 0.008 285)"
  primary: "oklch(0.2 0.006 285)"
  primary-hover: "oklch(0.3 0.006 285)"
  primary-ink: "oklch(0.99 0 0)"
  accent: "oklch(0.86 0.17 95)"
  accent-2: "oklch(0.8 0.17 78)"
  accent-hover: "oklch(0.82 0.17 92)"
  accent-ink: "oklch(0.22 0.03 85)"
  accent-soft: "oklch(0.96 0.06 98)"
  accent-text: "oklch(0.52 0.12 80)"
  accent-wash: "oklch(0.86 0.17 95 / 0.32)"
  up: "oklch(0.55 0.15 150)"
  up-soft: "oklch(0.95 0.05 150)"
  danger: "oklch(0.56 0.2 25)"
  danger-soft: "oklch(0.95 0.035 25)"
  scrim: "oklch(0.15 0.006 285 / 0.32)"
  tile-empty: "oklch(0.925 0.004 300)"
  darkroom: "oklch(0.1 0.003 285)"
  darkroom-2: "oklch(0.165 0.004 285)"
  darkroom-3: "oklch(0.22 0.005 285)"
  darkroom-ink: "oklch(0.965 0.002 285)"
  darkroom-ink-2: "oklch(0.76 0.005 285)"
typography:
  display:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "44px"
    fontWeight: 650
    lineHeight: 1.1
    letterSpacing: "-0.035em"
  headline:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "34px"
    fontWeight: 650
    lineHeight: 1.1
    letterSpacing: "-0.03em"
  figure-count:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "28px"
    fontWeight: 650
    letterSpacing: "-0.03em"
    fontFeature: "\"tnum\" 1"
  section:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "22px"
    fontWeight: 640
    letterSpacing: "-0.02em"
  sheet-title:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 640
    letterSpacing: "-0.02em"
  dateline:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 620
    lineHeight: 1.2
    letterSpacing: "-0.015em"
  title:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 620
    lineHeight: 1.25
    letterSpacing: "-0.015em"
  body:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.5
  control:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "14.5px"
    fontWeight: 560
  meta:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 500
    fontFeature: "\"tnum\" 1"
  label:
    fontFamily: "Geist Variable, Noto Sans Arabic Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "12.5px"
    fontWeight: 600
rounded:
  tile-dense: "5px"
  tile: "8px"
  control: "14px"
  inset: "16px"
  menu: "20px"
  card: "24px"
  sheet: "28px"
  shell: "34px"
  pill: "999px"
spacing:
  frame: "12px"
  pill-gap: "12px"
  inset: "16px"
  card-gap: "16px"
  card-pad: "24px"
  pill-h: "56px"
  side-w: "56px"
  tabbar-h: "64px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
    typography: "{typography.control}"
    rounded: "{rounded.pill}"
    padding: "0 22px"
    height: "46px"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
  button-accent:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.accent-ink}"
    rounded: "{rounded.pill}"
    padding: "0 22px"
    height: "46px"
  button-ghost:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 22px"
    height: "46px"
  button-ghost-hover:
    backgroundColor: "{colors.surface-2}"
  icon-button:
    textColor: "{colors.ink-2}"
    rounded: "{rounded.pill}"
    size: "44px"
  icon-button-hover:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.ink}"
  chip:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 16px"
    height: "38px"
  chip-hover:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
  field:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "48px"
  segmented-selected:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
    rounded: "{rounded.pill}"
    height: "34px"
  nav-pill:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.pill}"
    padding: "6px"
    height: "{spacing.pill-h}"
  nav-item-active:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
    rounded: "{rounded.pill}"
    height: "44px"
  card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.card}"
    padding: "10px 10px 16px"
  memory-hero:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.accent-ink}"
    rounded: "{rounded.card}"
    width: "340px"
  sheet:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sheet}"
    padding: "20px 24px 22px"
    width: "500px"
  photo-tile:
    backgroundColor: "{colors.tile-empty}"
    rounded: "{rounded.tile}"
  viewer-button:
    textColor: "{colors.darkroom-ink}"
    rounded: "{rounded.pill}"
    size: "42px"
  caption-panel:
    backgroundColor: "{colors.darkroom-2}"
    textColor: "{colors.darkroom-ink}"
    rounded: "{rounded.card}"
    width: "380px"
---

# Design System: Photos

## Overview

**Creative North Star: "The Calm Console, Developed"**

Photos is the suite's calm console, built around photographs. A grey canvas holds a lighter shell with 34px corners on desktop; floating white pills run along the top and down the left, each group with a black indicator that glides to wherever you are; white 24px cards sit on the shell. Black is structure (where you are, what you do next). One saturated accent, chosen by the owner (yellow by default), marks the single thing worth noticing on a screen. The photographs supply every other colour, so the chrome stays near-neutral and recedes.

Inside the grid the photos lead: tiles with 8px corners and quiet gutters, grouped into day stories under plain sentence-case datelines ("Mile End, Tuesday, November 24"), each tile painted in its photo's own average colour before the image arrives. Open a photo and the room changes: the viewer and editor are always a darkroom, whatever the theme, with dark pills of controls and an agency-style caption under the picture.

Motion is the suite's grammar in GSAP and View Transitions: titles arrive word by word out of a blur, cards rise out of a blur in a cascade, indicators glide in 0.42s, pages slide under a frame that never moves, a new light or dark from OwnWing ID cross-fades in. Entrances never replay over the first paint, and every motion has a reduced-motion path in which content is simply there.

**Key Characteristics:**
- Three neutral layers: grey canvas, lighter shell (34px corners, 12px canvas margin), white pills and cards.
- Floating pill chrome with a sliding black indicator (top sections, left collections, phone tab bar).
- Black for structure and the main action; one owner-selected accent for the one highlight; photographs for everything else.
- One accent gradient card per screen: the first "on this day" memory.
- Photo tiles at 8px corners (6px on phones, 5px dense), ghost-filled in each photo's own colour.
- The viewer and editor are a permanent darkroom.
- Light by default; dark follows the system or the toggle; both first-class.

## Colors

A near-neutral grey family (hue 285 to 300, chroma under 0.01) carrying black, one owner-selectable accent, fixed green and red for state, and a separate darkroom ramp for the viewer. Every token is OKLCH in `web/src/styles/tokens.css`; dark mode redefines them under `[data-theme="dark"]` and `prefers-color-scheme: dark` (dark values in the sidecar).

### Primary
- **Console Black** (primary, primary-hover, primary-ink): primary buttons, the sliding nav pill and circle, the selected segmented option (density: Stories / Days / Months), chips on hover, the scrubber's year label, the map pin count, toasts, the active More tile, the selected person ring. In dark mode it inverts to near-white with dark text, so it stays the highest-contrast element.

### Secondary
- **Owner Accent** (accent, accent-2, accent-hover, accent-ink, accent-soft, accent-text, accent-wash): the frontmatter values are the default, yellow. The accent is built from hue `--ah` and chroma `--ac`, set by `:root[data-accent="…"]`: yellow (the default, and the one accent with its own override block: a dark accent ink, a deeper gold accent-text, a dark selection tick), orange (37 / 0.2), rose (5 / 0.2), violet (290 / 0.21), blue (258 / 0.19), teal (190 / 0.12), emerald (158 / 0.15), amber (70 / 0.16) and graphite (a near-black override). Accent-2 is the deeper end of the gradient. The accent paints the memory hero card, the logo mark, the owner's avatar, the scrubber thumb, the working dot, the selection tick and the accent wash behind a selected tile, and the crop frame. Accent-soft tints the text selection and the 4px focus halo of fields.

### Tertiary
- **Up Green / Danger Red** (up, up-soft, danger, danger-soft): Desk categories (camera in green, unsure in red), destructive menu items and buttons, the Trash count badge, the guard banner, field errors.

### Neutral
- **Console Grey** (canvas): the room around the shell and the frame edge drawn over scrolling content.
- **Shell Grey** (shell): the body background and the fading top bar.
- **Card White** (surface), **Well Grey** (surface-2), **Deep Well** (surface-3): pills, cards, sheets; segmented tracks, chips, icon circles, hovers, More tiles; album placeholders.
- **Hairline** (line, at 60% on panels) and **Firm Hairline** (line-strong): panel borders, dividers, field borders, scrollbars.
- **Ink / Ink Two / Ink Three**: text, secondary text and labels, metadata and inactive icons.
- **Empty Tile** (tile-empty): placeholder behind faces, card photos and map pins before their image.
- **Darkroom** (darkroom, darkroom-2, darkroom-3, darkroom-ink, darkroom-ink-2): the viewer background, the caption panel and editor panel, and their text. These do not change with the theme.

### Named Rules
**The Owner's Accent Rule.** Emphasis reads `--accent` or one of its variants, never a literal hue, so all nine choices and both themes work. The accent is per device (`photos-accent` in localStorage), applied before first paint by the inline script in `index.html`, and picked in Settings › Appearance. Light or dark is not Photos' own: it is the person's one OwnWing setting (their OwnWing ID account), which the Photos server keeps per person and serves in `/api/session`; the page paints first from this browser's copy (`ownwing-theme`), then applies the served value.

**The Legible Accent Rule.** The accent fill is for surfaces; marks on pale surfaces use accent-text. Focus rings, the caret, focused field borders and the person-name underline read `--accent-text`, because the default yellow fill is too light to draw a ring on white. Anything set on top of the accent (the mark's glyph, the avatar initial, hero card type, the selection tick through `--accent-tick`) reads `--accent-ink`: dark on yellow, white on the others. Never a literal white on the accent.

**The Black Is Structure Rule.** Black marks where you are and what you do next; the accent marks the one thing worth noticing. Do not swap them.

**The Photos Bring The Colour Rule.** Chrome stays in the neutral ramp. Colour on a screen comes from the photographs, the owner's accent, and the fixed state colours, nothing else.

## Typography

**Font:** Geist Variable for every word and number, with Noto Sans Arabic Variable for Arabic (`dir="auto"` text and the `.ar` utility switch the stack order), then ui-sans-serif, system-ui.

**Character:** One clean grotesk, tight negative tracking on headings, and tabular figures for every count and date, so numbers line up without switching to monospace.

### Hierarchy
- **Display** (650, 44px, 1.1, -0.035em; 36px on phones): the library greeting ("Bonsoir"), revealed word by word.
- **Headline** (650, 34px, 1.1, -0.03em; 30px on phones): page titles through the page header, one per page, with a 70ch note in Ink Two below. The person name field uses the same size.
- **Figure Count** (650, 28px, tabular; 24px on phones): the search result count.
- **Section** (640, 22px) and **Sheet Title** (640, 20px): section headings and sheet titles.
- **Dateline** (620, 17px, 1.2; 15 to 14px when dense): the day-story headings in the grid, with a 13px Ink Three count beside them.
- **Title** (620, 16px, 1.25): card titles (18px on album cards), Desk card headings, the viewer caption dateline.
- **Body** (400, 15px, 1.5): all running UI text. Inputs are 16px.
- **Control** (560, 14.5px): buttons, menu items, nav items (14px / 520).
- **Meta** (500, 13px, tabular): card meta, counts, list explanations, field labels.
- **Label** (600, 12.5px): Desk category pills, menu group labels.

### Named Rules
**The Tabular Figures Rule.** Every count, date and year a person reads as data uses tabular numerals (the `figures` utility or the counted classes).

**The Sentence Case Rule.** Labels, pills, datelines and headers are sentence case at normal tracking. There is no uppercase tracked label style.

## Layout

Desktop (from 768px): a 12px canvas margin frames the shell (34px corners, drawn as a fixed edge over everything that scrolls). Inside, 16px padding; along the top a row of 56px pills 12px apart: the logo pill (mark plus wordmark), the sections pill (Home, Library, Memories, People: the phone's tabs), then right-aligned the search pill (clamp 200 to 420px) and a working-count pill. Down the left a 56px column of stacked pills holding the places, in the More sheet's groups, each pill with its own sliding black circle: Library (Favorites, Albums, Folders, Videos, Live Photos, Private), Discover (Places, Pets), Tidy up (Desk, Similar, Archive, Trash), Backup; at its foot, bottom left as in every Home web app, a pill with the initials avatar, whose menu opens to its right and reads, as in every OwnWing app and on the iPhone: name and @username, Settings, Your OwnWing account, Sign out. Under 820px of height the column tightens to 38px buttons; under 790px the places scroll while the avatar stays in view. The window itself scrolls under the fixed frame, so the virtualised grid and the year scrubber keep native scrolling. Below 1000px nav items drop to icons, the wordmark and the working pill go.

Pages open with a header (blur-revealed title, one note line, right-aligned actions), then a list bar (count, one-line explanation of the sort, density segmented control), then content. The list bar (and the search's count and order) sticks under the top pills or the phone header while a long page scrolls. The top bar, the phone header and pinned bars sit on solid Shell (Canvas inside the place sheet) with a clean edge: no gradient fade and no shadow. While photos pass beneath, the lowest bar (top bar or phone header, or the pinned bar once one is pinned) draws a 1px Hairline edge, faded in over 0.2s; at the top of a page there is none. Pinned, the count becomes a Surface pill beside the segmented control (the year scrubber starts below the pinned bar). One search field is on screen at a time: the top search steps aside while Home's hero field is visible and on the search page's own empty state. Cards sit 16px apart in auto-fill grids (folders min 200px, albums min 280px, people min 150px); memories run in a horizontal snapping row. The photo grid is justified day stories with the year scrubber in the right margin.

Phone (below 768px): no shell corners and no pill rows. A slim 56px header (mark and wordmark, a round search button, the avatar) that stays at the top on solid Shell with a clean edge, and the page's name replaces the wordmark once the page title has scrolled under it; content padding 12 to 16px with 112px bottom clearance; a floating 64px tab bar pill 12px above the safe area (Home, Library, Memories, People, More) whose black indicator grows the active tab into icon plus label. More is a bottom sheet of 20px Well Grey tiles in three columns under the same group headings as the desktop's left column (Library, Discover, Tidy up, then Backup); places only. Cards gap 10px; people cards sit three across.

Spacing is a loose 2px/4px rhythm: 16px between cards, 22 to 24px inside main cards, 12px between pills, 22px under the page header.

## Elevation & Depth

Depth is tonal first: grey canvas, lighter shell, white panel with a 60% hairline and no shadow at rest. Shadows answer state or mark what floats: interactive cards lift 3px with the Hover shadow on fine pointers; menus, sheets, the selection bar, the scrubber label and toasts carry the Raised shadow; the black indicators and primary buttons carry short dark drop shadows; the hero memory carries an accent glow. Overlays dim with a 32% scrim (50% in dark), never with blur. Under `prefers-contrast: more`, panel borders become Firm Hairline.

### Shadow Vocabulary
- **Small** (`0 1px 2px hsl(var(--shadow-tint) / 0.04)`): reserved token, minimal use.
- **Hover** (`0 2px 4px hsl(var(--shadow-tint) / 0.04), 0 10px 24px -8px hsl(var(--shadow-tint) / 0.12)`): hovered cards and person cards, focused search pill, the map count.
- **Raised** (`0 6px 12px hsl(var(--shadow-tint) / 0.06), 0 28px 60px -12px hsl(var(--shadow-tint) / 0.22)`): menus, popovers, sheets, the selection bar, toasts, the login card.
- **Indicator** (`0 6px 16px -6px oklch(0 0 0 / 0.45)`, 0.7 in dark): the sliding nav pill and circle.
- **Black button** (`0 10px 22px -12px oklch(0 0 0 / .55)`): primary buttons.
- **Accent glow** (`0 18px 40px -16px` accent at 70%, plus a white 25% inset top edge): the hero memory; the mark uses a smaller version.
- **Tab bar float** (`0 18px 40px -18px oklch(0 0 0 / .45)`): the phone tab bar.

### Named Rules
**The Flat Until Touched Rule.** Cards are flat at rest; they lift 3px with the Hover shadow only for a fine pointer on an interactive card. No backdrop blur anywhere.

**The One Hero Rule.** Each screen has at most one accent gradient card. On the library it is the first "on this day" memory; every other card is white.

**The Darkroom Rule.** The viewer and the editor are always dark (darkroom ramp), whatever the theme. Their controls are dark pills at 82% over the photo with a 8% white hairline, and top and bottom gradient scrims keep text legible over any picture. This is the one place translucency belongs.

## Shapes

Round and soft, stepped by object size. Everything pressable is a full pill or a circle: buttons, nav items, icon buttons (44px), chips, segmented controls, the avatar, the tab bar, the selection bar, viewer controls. Fields are 14px. Card photos are inset at 16px (13px on phones) inside 24px cards (20px on phones). Menus, popovers, More tiles and toasts are 20px; sheets 28px (top corners only on phones); the desktop shell 34px. Photo tiles are the one small radius: 8px, 6px on phones, 5px in the densest grid, so the grid belongs to the same rounded world without competing with it. Map pins are 14px rounded squares with a 3px white border. The logo mark is a 30% squircle in the accent gradient.

## Components

### Buttons
Round, solid, quick to press.
- **Shape:** full pill, 46px (50px wide variant); 44px circular icon button.
- **Primary:** Console Black with white text and the black button shadow; hover to primary-hover.
- **Accent:** the owner's accent with accent ink, for a highlighted action.
- **Ghost:** Card White with a 60% hairline and ink text; hover to Well Grey. Sits beside a primary (Cancel, Merge, Show hidden).
- **Danger:** danger-coloured text on a ghost button.
- **Press:** scale to 0.97 over 140ms (0.94 for icon buttons); disabled at 50% opacity. Press scaling is off under reduced motion.

### Chips
- **Style:** 38px Well Grey pill, 14px / 520 ink text; hover fills black with white text (search suggestions).
- **Category pill:** 28px pill, 12.5px / 600, Well Grey with Ink Two by default, up-soft/up for camera, danger-soft/danger for unsure.

### Cards / Containers
- **Corner Style:** 24px (20 to 22px on phones).
- **Background:** Card White; the photo inset at 16px corners, 4:3 (albums 3:2, memories 16:10).
- **Shadow Strategy:** flat; Hover lift on fine pointers (see Elevation).
- **Border:** 1px Hairline at 60%.
- **Internal Padding:** 10px around the photo with 8px text inset on photo cards; 22 to 24px on Desk and search section cards.

### Memory hero card (signature)
The first "on this day" memory: a 160-degree gradient from accent to accent-2, accent-ink type, a soft white radial highlight at lower right, a white 25% top edge and the accent glow; 340px wide (280px on phones) beside 300px white memory cards.

### Photo grid (signature)
Day stories: a lead photo beside a justified run under a sentence-case dateline and a tabular count. Tiles fill with the photo's average colour, then its thumbhash, then the image fades in over 180ms; hover zooms the image to 1.03. Video, Live and favourite glyphs sit as white masked icons with a soft drop shadow. Selecting shrinks every tile to 0.94; a selected tile shrinks to 0.84 over an accent wash and gets a 22px accent disc carrying the accent-ink tick and a surface ring. The year scrubber is a column of 11.5px Ink Three years, a 20px accent thumb and a black year pill on hover; it can be typed into. On phones the index takes touches only on its black 26 × 44px handle, and only while it shows, so photos along the right edge stay tappable.

### Home (added 2026-11-26)
The front door at `/` (the timeline moved to `/library`). A hero card (60vh, 28px corners) holds three rows of library photos tilted -6° and drifting in opposite directions (90–126 s loops), veiled by a radial wash of the shell colour so the centre stays calm. On it: the greeting (72px, word by word), the date and library size, a 66px search pill whose placeholder cycles through example searches (each idea rises out of a blur), a black round go button, and quick-search chips. Below: Recently (the last days, each a card with up to three photos), For you (memory cards), Browse (category cards with a cover photo and a white icon badge: Recent, Favorites, Videos, Live Photos, the agreed folders, Memories, People, Places, All folders), People (faces) and Places you have been (square photo cards that open the map area). Reduced motion stops the drift.

### Memories (added 2026-11-26)
A Memories page (main menu and phone tab) and a "For you" shelf on the library. The featured memory is a full-width photo card (46vh, 28px corners) that drifts slowly (scale 1.02 → 1.12 over 18 s) and fades through up to four photos; its title arrives word by word. Shelves (On this day, Trips, Moments, People, Seasons, Years) are sideways rows with arrow buttons on wide screens. Cards are full-bleed photos (3:4, 22px corners; square for moments, 4:3 for years) with the title and a short note set in white over a dark gradient at the foot; hovering lifts the card and leafs through its photos. People are round faces on a surface ring. No kicker labels: the kind of memory reads from the shelf and the note. Reduced motion stops the drift and the leafing.

### Views (added 2026-11-26)
Every photo list offers four views from one switcher (a segmented pill whose black indicator slides, icons with labels on desktop, icons only on phones), remembered per browser:
- **Stories**: the day stories above.
- **Grid**: justified rows at the photo's own shape. Small groups by month (92px rows, 62px on phones), medium and large group by day (168px and 320px; 104px and 190px on phones).
- **Squares**: even square tiles cropped to fill, from a target size (110, 190, 300px; 74, 120, 180px on phones). Small groups by month.
- **List**: 64px rows (68px on phones) grouped by month. A 52px rounded thumbnail, then the file name over its caption or camera, the date and time, kind and pixel size, file size, and place · folder. A hairline separates rows; hover lifts a row onto the white surface; a selected row takes the accent soft fill with the tick over its thumbnail. On phones the row shows the name and size over the date and kind.

Grid and Squares add a zoom pill (minus and plus) beside the switcher. Pinching or ctrl + scrolling zooms the same way. Share-link visitors get no List view. Search results by relevance stay one justified block.

### Smart surfaces (added 2026-11-28)
- **Search chips:** under the search field, how a question was read: Surface pills with a small Ink Two glyph (person, pin, calendar, film) and a round x that searches again without it, then "+ rest" in Ink Two. They replace "Read as French" when the question had filters.
- **Desk learned line:** a sparkle glyph and one sentence of held-out accuracy under the sorter's note; "Pre-label N it is sure about" is a ghost pill beside the primary "Review one by one", opening the review deck on its History tab.
- **Similar photos:** one panel card per moment (date, shot count, Keep all and Trash N pills), a horizontally scrolling row of 168 px tall shots (132 on phones); the kept shot has a 3 px accent ring and an accent "Keep" pill, the others sit at 62% until hovered; a favourite shows a white heart.
- **Private:** a white lock glyph bottom right of a tile (the heart sits bottom left); the details panel line "Private / Mark private" with the reason in small text; a Private collection in the side column and the phone More sheet.
- **Details panel:** "What Photos sees" (the description, magic-wand glyph) and "Text in this photo" (six lines, "All N lines" and "Copy" as small translucent pills on the darkroom panel).
- **Text on the photo:** when Photos read text, a round text-frame button (46px, the darkroom pill) sits at the bottom right. Text mode dims the photo to 62% and lights each line (white 13% wash, 1px white 22% ring, backdrop brightness 1.55); a white "Copy all" pill, "Copy" once something is selected, sits beside it, and the caption fades out. The selection is a translucent blue (oklch 0.72 0.14 245 / 45%) over the printed words. Desktop shows an I-beam over text at any time.
- **People:** "Same person?" cards (two 84 px faces, Not the same as ghost, Same person as primary) above the lists; "Maybe <name> too" on a person's page: 72 px faces with a dismiss and a black confirm circle under each, and "All N are".

### Inputs / Fields
- **Style:** 48px tall, 14px radius, Firm Hairline border, Card White, 16px padding, 16px text; label above in 13px / 560 Ink Two.
- **Focus:** border turns accent-text with a 4px accent-soft ring; the global focus-visible ring is 2px accent-text, offset 2px.
- **Icons:** Solar (480 Design, CC BY 4.0) from the generated `web/src/icons.tsx`: Linear at rest, Bold for the active tab, a favourite and selected states; 2px-stroke Linear where an icon must read heavier (small arrows, ticks). Rounded squircle shapes that match the pills. The editor's adjustment glyphs stay the app's own minimal set.
- **Desk moves:** each sorter decision is a row with a 64px rounded thumbnail of the file (a duplicate shows the library copy it repeats; videos carry a duration badge) that opens the photo in its folder, the file name, a category pill in its destination hue, an arrow to the destination folder (a link) and the reason.
- **Review deck (Needs your eye):** a full-screen light table on one 24px grid. Left: the whole photo on a white card (small preview first, sharpened by the large one; a video waits as its poster with a play button), and under it the queue number, file name, date and size, and Open preview (P). Right, a 360px panel: a Label / History segmented switch; in Label, "What the model sees" as four colour-coded meters, five numbered destination rows (hue dot, label, the exact folder) with the suggestion ringed in its hue, and Back / Skip / Trash / Take back; in History, every labelled photo newest first (48px thumbnail, name, a hue pill that is a select to change the label, a clear button). Choosing only labels (a tilted "Labelled" stamp on the photo); nothing moves until the full-width Apply button at the panel's foot, whose confirmation lists the count per destination; after applying, a green bar in the panel offers one Undo for all. Labels wait on the device until applied. Keys 1-5 label, Enter takes the suggestion, Delete labels for the trash, Space skips, Z takes back, H shows the history. Destination hues: Camera green, Photos without camera info blue, Screenshots violet, Memes orange, Documents teal, trash red.
- **Back to top:** a 48px round Console Black button with a bold up arrow, bottom right (clear of the year scrubber; above the tab bar on phones). It rises in after about one and a half screens of scrolling, scrolls smoothly to the top (instantly under reduced motion), and hides while a selection bar, the viewer or the review deck is up.
- **Place sheet:** a place's photos rise from the bottom over the map (0.55s iOS sheet curve) with a grabber, a 30px title and a round close button; the map stays mounted and sticky behind a 22% scrim, so tapping it, the close button or Escape lowers the sheet back onto the same map view. Its title (shrinking into a 17px pill) and round close button, then its view bar, stay pinned on solid Canvas while its photos scroll; a photo opened from it covers the whole app, bars included.
- **Folder path:** a folder page's title is its full path (Photos › Camera › 2026 › 2026-11): parents are Ink Three pills that turn Ink on a Well Grey hover and open that folder; the open folder is the last part in Ink with an accent-text open-folder glyph. Paths deeper than four parts fold the middle into a "…" menu. On phones the parents sit on one 15px line above and the open folder alone is the title.
- **Search pill:** a 56px pill (52px in pages, 60px on the search home) whose border firms and gains the Hover shadow on focus.
- **Error:** 14px danger text below.

### Navigation
- **Top sections pill (desktop):** a 56px white pill of 44px items in 14px / 520 Ink Two; the active item turns white over a black pill that glides between items (0.42s, photos.inOut) and retargets mid-flight.
- **Left column (desktop):** one vertical pill per More group, of 42px circular buttons, each with its own sliding black circle; the Trash count is a red badge.
- **Tab bar (phone):** a floating 64px white pill; the black indicator grows the active tab into icon plus label.
- **Segmented control:** a pill track (Card White with hairline for density, Well Grey in sheets) with 34 to 36px options; the selected one is black.

### Accent picker
Circular swatches in a radio group labelled "Accent colour", in Settings › Appearance at 34px, with one line under them: light or dark is set for every app in your OwnWing account (a link). The selected swatch gets a surface ring then a 2px ink ring and a check.

### Sheet
Dialogs rise out of a soft blur, centred at up to 500px with 28px corners and the Raised shadow; on phones they slide up from the bottom (0.36s drawer ease) with 28px top corners. Title 20px / 640; footer actions right-aligned over a hairline.

### Viewer and caption (darkroom)
A full-bleed Darkroom stage. Top: a 46px back circle and a pill of 42px actions, both darkroom pills; a 50px previous/next circle on each side. Bottom left: the agency caption (dateline in 16px / 620 with the time in Darkroom Ink Two, place, two lines of description) over a gradient. Info opens a 380px darkroom-2 panel floating 12px from the right with 24px corners (a bottom sheet on phones). Chrome hides together on tap.

## Do's and Don'ts

### Do:
- **Do** build screens from white 24px cards on the shell, 16px apart, with at most one accent gradient card.
- **Do** colour emphasis through `--accent` and its variants so every accent and both themes work.
- **Do** use black (primary) for the main action, the active place and the selected option.
- **Do** make everything pressable a full pill or circle; fields at 14px, menus at 20px, photo tiles at 8px (6px phone, 5px dense).
- **Do** set every count, date and year in tabular figures.
- **Do** use the motion grammar: photos.out (0.23, 1, 0.32, 1) for arrival, photos.inOut (0.77, 0, 0.175, 1) for indicators; word-by-word blur titles (y 10, blur 10px, 0.7s, 70ms per word); card blur-rise cascade (y 18, scale 0.985, blur 8px, 0.65s, 60ms stagger, 0.5s cap); page View Transitions under a still frame (push in from the right going deeper, from the left going back, 340ms); a light or dark change cross-fading (320ms); menus growing from their trigger (170ms); sheets out of a 4px blur (240ms).
- **Do** keep the first paint complete (no entrance over boot) and give every motion a reduced-motion path.
- **Do** keep the viewer and editor dark in both themes.

### Don't:
- **Don't** hard-code a hue for emphasis, or let the accent stand in for good, bad or danger.
- **Don't** add a second gradient or filled card to a screen.
- **Don't** use backdrop blur, or translucency on the light console; translucent dark pills belong only to the darkroom over a photo.
- **Don't** add uppercase tracked labels or eyebrows above titles.
- **Don't** add square or slightly rounded buttons; buttons are pills.
- **Don't** let chrome compete with the photos: no coloured panels, no decorative fills in the grid.
