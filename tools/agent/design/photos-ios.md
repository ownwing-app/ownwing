# Photos on iOS: design and feature spec

Goal (owner, 2026-11-29): the best-designed iOS app possible, as close to the Photos web app as a
native app should be, with **every** web feature. Source of truth for behaviour is the web code
(`apps/photos/web/src`), not DESIGN.md where they disagree. Inventory of the web taken 2026-11-29.

## Shape on iOS

The owner's structure (2026-11-30): every setting is seen once, the bars hold only places in Photos,
web and iPhone are the same. Account matters (passcode, passkeys, devices, Face ID, Animations,
Haptics, light or dark) live only in Your OwnWing account.

- Home's hub opens Photos full screen (zoom from its card); "‹ Home" (top left) goes back.
- **Tab bar** (native, Liquid Glass): Home · Library · Memories · People · More, the web's tabs.
  iOS shows five at most, so there is no search tab: Home's search field and the toolbar's
  magnifying glass (top right, every root page) open Search.
- **More** = the web's More sheet, grouped the same: Library (Favorites, Albums, Folders, Videos,
  Live Photos, Private) · Discover (Places, Pets) · Tidy up (Desk, Similar, Archive, Trash, red
  count) · Backup. Places only: no Settings, theme or accent rows.
- **Account menu** (top right, your initials): OwnWingUI's `ModuleAccountMenu`, the same in every
  module and as on the web: name and @username, Backup (Photos' extra), Settings, Your OwnWing
  account, All apps, Sign out. The backup ring circles it. Photos sets no `preferredColorScheme`:
  the app's `ownwing.appearance` applies.
- Page heads: the web's big title + note paragraph; the nav bar shows the page name once the
  title scrolls away (the web's `titled` header state at 72 px).
- Viewer: darkroom, zoom transition from the tile (the web's "lift"), swipe, pinch 1–8×,
  double-tap 2.5×, swipe down to close, full resolution above 1.4×.
- Tokens: `Theme/PhotosTheme.swift` computes every colour from the web's OKLCH numbers (accent
  derived from hue/chroma; yellow and graphite overrides). System font (SF) with the web's sizes
  and tracking: page title 30/650/−0.03em, Home greeting 44–72/680, section 21/640, dateline
  17/620, body 15, meta 13 tabular. Radii: tile 6, control 14, card 24, sheet 28.
- Motion: springs, critically damped by default (response 0.35), a little bounce only after a
  flick; the web's 0.28 s `photos.out` maps to `.spring(response: 0.35, dampingFraction: 1)`.
  Reduced motion (the system's, or the app's Animations, `ownwing.motion`): cross-fades, no drift.
- Haptics where the web vibrates: long-press select (8 ms → `.selection`), ruler snap to zero.

## Screens (web file → what iOS must have)

| Screen | Web | Must have |
|---|---|---|
| Home | `pages/Home.tsx` | drifting marquee hero (3 rows, −6°, 90/108/126 s), greeting (Bonjour/Bonsoir or English per pref), date + count, search field with cycling ideas (9, 3.2 s), chips Sunsets/Snow/Food/Night/Selfies/Documents; Recently (4 day cards → day memory), For you (3 on_this_day, 3 trips, 3 moments), Browse tiles (Recent, Favorites, Videos, Live, Camera, Screenshots, Documents & receipts, Memes & graphics when present, Memories, People, Places, All folders), People row, Places you have been (→ area) |
| Library | `PhotoList.tsx`, `grid/*` | head "Library" + note; count + view switcher: Stories / Grid s·m·l / Squares s·m·l / List (+/− for grid & squares); pinch (1.35 in / 0.74 out); justified rows (layout.ts ported exactly: lead photo, packed small days, No date group, datelines with place from /api/daylabels, year only if not this year); year scrubber + typed go-to (EN/FR/AR months, Arabic digits); thumb ladder colour → thumbhash → image; badges (duration, RAW, video/live glyph, heart, lock) |
| Selection | `Grid.tsx`, `PhotoList.tsx` | long press (haptic) then drag-select; tap toggles; bar: N selected, Favorite, Add to album, Share link, Move, Dates, Place, Archive, Trash, Select all; Trash view: Restore, Select all; Desk: File as… |
| Viewer | `viewer/Viewer.tsx` | top: back, file name, ♥, Info, ••• (Share link, Save/Download original, Show in folder, More like this, Archive, Edit, Rotate, Trash); bottom caption (dateline, time, place, description); video (hevc=1, 202 "Preparing…" poll 2.5 s); Live (hold to play); Live Text (server lines; iOS: VisionKit selection over the photo + "Copy all") |
| Info | `viewer/Caption.tsx` | Date ✎ (with source), Caption ✎, Place ✎, Camera, File ✎ (rename), Folder ✎ (move), Faces (→ person), Albums (+ add), What Photos sees, Text in this photo (copy), Private toggle (+ reason), RAW kept (download), Live note |
| Editor | `viewer/Editor.tsx` | Cancel, Undo/Redo/Reset (80), Revert, Save; Adjust: Auto, Exposure, Brilliance, Highlights, Shadows, Contrast, Brightness, Black point, Saturation, Vibrance, Warmth, Tint, Vignette (−100…100 ruler, snap at 0 with haptic, tap tool to mute); Filters (Original, Vivid, Vivid warm/cool, Dramatic, Dramatic warm/cool, Mono, Silvertone, Noir; amount 0–100; NAS-rendered thumbs); Crop: straighten ±45°, aspects Free/Original/Square/4:5/3:4/2:3/9:16 + portrait/landscape, flip, rotate, reset, thirds; server preview (110 ms debounce), hold to see original |
| Sheets | `actions.tsx` | Move (breadcrumb, new folder, note about Nextcloud), Rename (stem + fixed ext; Live note), Date (single: date+time+tz; several: shift days/hours or set same), Place (coordinates paste, remove; **iOS adds a map picker**), Caption, Album (new + list), File as (5 categories), Share (title, expiry day/week/month/never, password, allow downloads → link, Share…, Copy) |
| Undo | `actions.tsx:44` | every file change toasts with Undo (7 s) → `/api/ops/undo` |
| Memories | `pages/Memories.tsx` | featured card (title, note, "{Kind} · picked for today", Open memory, 3-photo mosaic); shelves (3:4 cards; theme square; year 4:3; person round); notes per kind; detail = range timeline |
| People | `pages/People.tsx` | Show/Hide hidden, Merge mode (pick ≥2, confirm), Pets; "Same person?" cards (Not the same / Same person); named + "Not named yet" grids; person page: big face, inline name, Hide/Show, "Maybe X too" (× / ✓ / All N are), grid |
| Places | `pages/MapPage.tsx` | map with photo-pin clusters (count badge), "N photos with a place", tap cluster → zoom or area sheet (grid of the bbox); remembers camera |
| Albums | `App.tsx:318` | New album, cards (cover, name, N photos · date); album page: Share, Rename, Delete (+ iOS adds remove from album via selection) |
| Folders | `App.tsx:232` | folder path (`FolderPath`: Photos › parents › open folder; each parent goes to it, popping back when it is in the stack; iOS scrolls a long path, opened at its end, where the web folds after 4), cards (cover, name, count · latest), grid of the folder |
| Desk | `pages/Desk.tsx` | sorter mode (Files uploads / Shadow / Paused + notes), learned line, Similar link, Tidy a folder (preview → Move N), Latest moves (12, undo each), Needs your eye (Pre-label N, Review one by one) + To review grid |
| Review deck | `pages/Review.tsx` | photo, meters (Photo/Meme/Screenshot/Document), 5 choices (suggested ringed), Skip, Trash, back, undo label, History tab, Apply N labels (confirm), labels kept on the device until applied |
| Search | `pages/Search.tsx` | empty: title, note, People row, Try chips; results: N photos, interpretation chips (× removes), "Read as French, also searched …", Best matches / By date |
| Similar | `pages/Similar.tsx` | Keep the best, trash N; groups (Keep all, Trash N, tap to keep, See them larger → more like this) |
| Collections | `App.tsx:125-133` | Favorites, Videos, Live, Archive, Private, Pets, Trash (Empty the trash, Restore) with the web's notes and empty copy |
| Settings | `pages/Settings.tsx` | in this order, titles as on the web: Browsing (open on, default view, greeting), Library (stats, Rescan), Phone backup (→ Backup), Sorter (mode), Trash and upkeep (keep deleted 7/14/30/60/90 days, nightly hour), Sharing (copy, revoke), Appearance (accent only; light or dark is the OwnWing account's), About (version, ML Running / Not reachable). No Security, no Empty now (Trash page), no Desk link (nav) |
| Live updates | `App.tsx:83` | `/api/events` SSE → refresh (400 ms debounce); scan-guard banner |

## Backup (iOS only by nature; the web lists the devices)

`PhotosFeature/Backup/`: `PhotosBackup` (engine, one per app, alive in background launches),
`PhotoSource` (PhotoKit, change token, limited library), `BackupTransfer` (background URLSessions,
chunk files), `BackupStore` (SQLite), `BackupScreens` (page, first-run sheet, albums, Needs a
look, On this iPhone, avatar ring, Home pill, Settings row). Rules in `PhotosCore/Backup/`.

Entry points:
- the ring around the account menu's initials, and Backup in that menu;
- Backup in More (its own group) and Settings › Phone backup;
- a glass pill on Home while busy, paused, or with something to look at (an invitation once when
  backup was never turned on);
- "Backed up from" in Info.

Free up space (`FreeUp.swift`, `FreeUpScreens.swift`, rules in `PhotosCore/Backup/FreeUpRules.swift`):
icon `trash` (`FreeUpSpace.symbol`, the owner's choice), a floating tinted-glass "Free up 2.4 GB" button on Home, Library and Backup (shown as soon as anything backed up is still on the phone, no minimum, owner 2026-11-30;
touch and hold to hide until more is backed up), a row under Backup's status card, and one
large sheet presented from Photos' root (`.photosFreeUpHost()`): accent icon, the size as the title,
a thumbnail strip, keep recent / favorites, "Staying on this iPhone" with reasons, the safety
notes (NAS confirms, Recently Deleted 30 days, iCloud), one primary button. Route
`photos/more/freeup` opens it (Debug).

Deleted in Photos: photos this phone backed up that were deleted in Photos since (`refreshGone`, at
most every 30 s: on the Backup page, before each Free up count and check, after each backup pass).
They count apart from "backed up" (`BackupCounts.gone`), get a grey trash badge in On this iPhone,
a "Deleted in Photos" row in Activity and a sheet (thumbnails marked In trash / Deleted, Back up
again, Delete from iPhone too). Free up keeps them ("were deleted in Photos"), and leaves out of
the button's count for an hour whatever its last check found the server doesn't hold. Route
`photos/more/backup-deleted` (Debug).

Backup page order: status card, Activity (Free up space, On this iPhone, Needs a look, Deleted in Photos), then the
switch and settings. Needs a look groups issues by kind with a Fix menu per photo and a fix for the
whole group; Skipped by you lists what the person left out. Route `photos/more/backup-issues` (Debug).

Demo mode: `OWNWING_DEV_BACKUP_DEMO=1` (+ `OWNWING_DEV_OPEN=photos`, `OWNWING_DEV_ROUTE=photos/more/backup`)
shows fixed numbers with no server and no photo permission (UI tests, screenshots); Free up
space then offers 2.4 GB and deletes nothing.

Web-only by design: the public share page `/s/:token` (iOS creates and manages links).
iOS additions (no web loss): Save to Photos / share sheet with the original file, context menus
with previews on tiles, VisionKit Live Text, map place picker, haptics.

## Done / to do

Tracked in `tools/agent/parity.md` (Photos section); update both when a screen lands.
