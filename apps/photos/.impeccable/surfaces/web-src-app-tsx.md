---
version: 2
slug: "web-src-app-tsx"
primary_target: "web/src/App.tsx"
related_targets: ["web/src/shell.tsx", "web/src/motion.tsx", "web/src/viewer/Viewer.tsx"]
---

Scope: the whole Photos app shell and every page in it (library, people, places, albums, folders, desk, search, collections), plus the viewer. Mode: Experience inside the photo grid and the viewer (the photos lead); the frame, cards, sheets, forms and the Desk follow Operate rules.

Audience and job: one owner (Montréal; English, French, Arabic) browsing, finding, sorting and fixing their own 11k-photo library on an iPhone PWA and on desktop; every action changes the real files.

## Direction contract

PINNED BY THE OWNER (2026-11-26): "Change the design to the suite's calm console, with the sidebar, the animations and so on." This pin replaces the earlier rolled direction ("The Picture Desk", seed 03c68302, 2026-11-25); that world is now an anti-reference, except the parts listed under Kept below.

THESIS: Photos is the suite's calm console, built around photographs: a grey canvas, a lighter rounded shell, floating white pills and white cards, black for structure and one accent the owner picks. The photographs supply every other colour.

OWN-WORLD: the suite's Calm Console, unchanged: canvas oklch(0.925 0.004 300), shell 0.962, white surfaces with 60% hairlines, 9 owner accents (`--ah`/`--ac`: the suite's 8 plus yellow, the default since 2026-11-26, which carries dark ink, stored in `photos-accent`), Geist with tabular figures, sentence case, 24 px cards, 34 px shell corners, 56 px pills, no glass. The one hero accent card per screen is the first "on this day" memory. Photo tiles get 8 px corners (5 px dense, 6 px on phones) and wider gutters, so the grid reads as part of the same rounded world. The viewer and the editor stay a darkroom, with solid dark pills.

FRAME: Desktop has floating pills along the top (the logo mark with the wordmark; the sections Library, People, Places, Albums, Folders and Desk with a sliding black pill; a search pill in three languages; the working count) and a left column of pills (light, dark and accent; the collections Favorites, Videos, Archive and Trash with a sliding black circle; the owner's avatar at the foot, its menu holding Settings and Sign out). The window scrolls under a fixed frame edge, so the grid's virtualisation and the scrubber keep native scrolling. Phones have a slim header (mark, search, avatar) and a floating 64 px tab bar (Library, Search, People, Albums, More) whose black indicator slides and grows the label; More is a bottom sheet with the remaining pages, the accent swatches and the theme.

MOTION: the suite's grammar in GSAP (`photos.out` 0.23,1,0.32,1; `photos.inOut` 0.77,0,0.175,1): page titles arrive word by word out of a blur; cards rise out of a blur in a cascade; nav indicators glide in 0.42 s; page changes are View Transitions (the frame stays still; deeper pages push in from the right, shallower ones from the left); the light/dark switch spreads as a soft circle from the button that asked; accent changes cross-fade; menus grow from their trigger; sheets rise out of a soft blur (they slide up on phones). Entrances never replay over the first paint. Every motion has a reduced-motion path.

Kept from the Picture Desk: day stories in the grid (a lead photo beside a justified run, datelines like "Mile End, Tuesday, November 24"), the typable year scrubber, agency-style captions under the photo in the viewer, ghost tiles in each photo's own colour, and one-line explanations of each sort.

FINISH: unreviewed and undocumented is unfinished; this build ends with a screenshot review on desktop and phone in both themes, DESIGN.md written from the built app, and the app icon regenerated from the in-app mark.

Unresolved: French/Arabic interface strings (English first, catalogued).
