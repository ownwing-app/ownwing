# OwnWing on Android: Material 3 Expressive in the brand's rooms

The Android app is **Google's Material 3 Expressive** wearing OwnWing's brand (`ownwing-design`,
decision `tools/agent/decisions/0025-the-rebrand.md`): Material's components, gestures, icons and shapes; the brand's flat
paint, ink, words and birds. It has the same screens, words and features as the web and the iPhone
(`tools/agent/parity.md`), each in its platform's idiom
(`tools/agent/decisions/0012-android-material-expressive.md`).

**Never on Android:** trailing chevrons on rows, iOS segmented controls, centred iOS-style titles, sheets with a
"Done" in the corner, Apple's greys. **Never in the brand:** a gradient, a wave on the paint, the OwnWing mark in a box, an app's
logo as a puzzle piece (only the house is a puzzle), a tint generated from a seed.

## Foundation (`app/src/main/java/app/ownwing/ui/`)

| Piece | What | Where |
|---|---|---|
| Theme | `OwnWingTheme(module, content)`: `MaterialExpressiveTheme` with the room's `ColorScheme`, `OwnWingType`, `OwnWingShapes`, `MotionScheme.expressive()`; `MaterialTheme.room` (a `Room`) carries what Material has no role for: `paint`, `onPaint`, `piece`, `ink`, `ground`, `well` | `ui/Theme.kt`, `ui/Seeds.kt` |
| Colour | the brand's values, day and night, in `Brand` (generated from `docs/brand/system/tokens.mjs`; never edit it); a room's own colours are worked out from its app's one bright colour by `RoomColors.of` (a port of `app()` in tokens.mjs, held to it by `RoomColorsTest`); `roomScheme` maps them onto Material's roles. An extension's colour is its `launcher.color`. Settings › Appearance › *Wallpaper colours* (Android 12+, off by default) uses the phone's dynamic scheme for every app | `ui/Brand.kt`, `ui/RoomColors.kt`, `ui/Seeds.kt` |
| Type | **Gabarito** 800 for titles, names and big numbers, **Google Sans Flex** for what is read and for anything that counts (`TabularNumbers`: Gabarito has no fixed-width digits). Body text stays 16 sp | `ui/Type.kt` |
| Shape | M3 Expressive's scale; the sheet's top corners 28 dp; buttons and chips fully round | `ui/Shapes.kt` |
| Motion | `MotionScheme.expressive()` springs; pieces, sheets, birds, keys and words move, the paint never does; shape morph on press; predictive back; shared elements from a grid cell to its viewer. Reduced motion: things are simply there | |
| Edge to edge | `enableEdgeToEdge()`, transparent bars; `SystemBarIcons` sets the icons from the paint under them; content pads with `WindowInsets` | `ui/Frame.kt`, `MainActivity.kt` |
| Sizes | from 600 dp a `NavigationRail` standing on the paint, and list-detail panes where the iPhone has a list and a detail (Files, Notes, Contacts, Settings) | `OwnWingNavigationRail`, `RoomRow`, `RoomPane` |

No hex in a screen: a Material role, or `MaterialTheme.room`. `primary` is the room's colour **as words** (4.5:1 on every
ground); a fill of the app's colour is `room.paint` or `room.piece`.

## The frame: paint above, a sheet below (`ui/Frame.kt`)

Every screen is a room: its flat **paint** from the top of the screen, the bar on it, and a **sheet** with round top corners that
holds the content and runs to the bottom. `RoomScaffold` is the screen with its bar, bottom bar and FAB; `RoomPage` a page that
scrolls; `RoomSheet` the sheet alone; `RoomPane` the second pane on a wide screen. A quiet moment inside it (`EmptyState`, a lock)
puts the whole frame on `ground`, and the paint is then only the floor its bird stands on.

- **A root screen** (`RootTopBar`): the app's logo (`LocalRoomMark`) at the start, search, bell and the person at the end, the
  title in Gabarito under them; it collapses on scroll.
- **A pushed screen** (`PushedTopBar`): the back arrow, the title in the bar. `TitledTopBar`: a pushed screen that is a place of its
  own (back, the logo, a large title). `PickedTopBar`: a selection's count.
- **The main button of a bar** (Save) is an `InkButton`: ink by day, white by night.

## Components: the OwnWing set (`ui/Components.kt`, `ui/Lists.kt`, `ui/Bars.kt`)

| Need | Use | Not |
|---|---|---|
| A root screen's title | `RootTopBar` on the paint (above) | a title over a grey page |
| A pushed screen | `PushedTopBar` / `TitledTopBar` | centred titles |
| Search | `OwnWingSearchBar`: a 56 dp pill on `well` at the top of the sheet, expanding to its results | an outlined text box |
| Groups of rows | **segmented lists**: `OwnWingGroup { OwnWingRow(…) }`, each row a tile on `ground`, 2 dp apart, the group's outer corners 20 dp, inner 4 dp; a `SectionHeader` in ink above | cards with hairlines |
| A row | `OwnWingRow`: leading 40 dp `IconTile` (a circle on the room's soft ground, its glyph in the room's words colour), headline `bodyLarge`, supporting `bodyMedium`, trailing a value, a `Switch`, a count or a `⋮`. 56/72/88 dp tall; no chevrons | chevrons, 44 pt iOS rows |
| An app's logo (a bar, Settings, a search result) | `ModuleMark`, `AppMark`, `MarkImage`: the generated tile (its colour, the ink line, the symbol inside it); OwnWing's own mark is `OwnWingMark`, free, never on a tile | a circle crop, a puzzle piece, a box round OwnWing's mark |
| The main action | `OwnWingFab` in the room's bright `piece` with ink on it, ink on a quiet screen's floor, shrinking to its icon on scroll (`rememberFabExpanded`); several create actions: `OwnWingFabMenu` | a lone round "+" |
| Switching views (Day/Week/Month, Grid/List) | `OwnWingSegmented`, a connected button group: the chosen one takes the room's paint | iOS segmented control |
| Actions on a selection, an editor's tools, a viewer's tools | `HorizontalFloatingToolbar` in ink (`roomToolbarColors`), at the bottom, above the navigation bar | a bottom sheet of icons |
| Tags, filters | `FilterChip` (ours, `ui/Controls.kt`: chosen = the room's paint, no check), `AssistChip`, `InputChip` | coloured text pills |
| Navigation between a module's places | `OwnWingNavigationBar` (3–5 places, the chosen one on a pill of paint); from 600 dp `OwnWingNavigationRail` on the paint | tab bars with tinted icons only |
| Loading | `LoadingState` (`LoadingIndicator`), `OwnWingRefresh`; a known amount is a `Meter`, a small count (up to `MaxSteps`) `PuzzleSteps`: joined pieces filling in | a wavy line, a spinner over a grey box |
| Choosing among few | `ModalBottomSheet` with a drag handle, a title and rows; a dialog (`AlertDialog`, `BasicAlertDialog`) only to confirm something destructive, with its icon | iOS action sheets |
| A date or time | `DatePickerDialog`, `DateRangePicker`, `TimePicker` (dial or input) | wheels |
| Feedback | `Snackbar` (with **Undo** after a delete, move or archive), from the screen's `SnackbarHost` | toasts |
| Many items to browse | `HorizontalMultiBrowseCarousel` / `HorizontalUncontainedCarousel` (Photos' memories and albums), `LazyVerticalGrid`/`LazyVerticalStaggeredGrid` | a vertical stack of big cards |
| Empty, locked, done | `EmptyState(title, text, bird, action)`: one bird standing on the floor of paint, the words under it, one ink button (`FloorScene` for a page of its own) | grey "No items" text, a glyph in a shape |
| Avatars, people | `Avatar`: 40 dp, initials on the soft ground; the person's own (`own = true`) is ink by day, white by night | |
| Destructive | `error`/`errorContainer`; the dialog's confirm is a `TextButton` in `error` | red text rows |

Spacing: 16 dp page margins (24 on medium+), 8 dp between controls, 24 dp between groups, 12 dp
inside cards. Touch targets 48 dp.

## Icons and marks (Pixel's, never iOS's)

- **Glyphs are Material Symbols Rounded** (weight 400, grade 0, optical size 24), generated, not a dependency:
  `clients/android/scripts/symbols.py` lists the names, downloads each SVG from `google/material-design-icons` at a pinned
  commit and writes `ui/symbols/Symbols.kt` (`Sym.Folder`, `Sym.FolderFill`; never edit it; licence
  `assets/licenses/material-symbols-APACHE-2.0.txt`). **Outline by default**; the `…Fill` twin only for the
  selected navigation item, a toggled state (starred, pinned, favourite, flagged) and solid status marks (done).
  Nothing imports `androidx.compose.material.icons` (the `material-icons-extended` dependency is gone). A glyph that
  points along the reading direction is in `AUTO_MIRROR`. Sizes: 24 dp standard, 20 dp in chips and small buttons,
  18 dp in dense chips.
- **Settings home icons** (`SettingsIcon`): a 40 dp circle on the room's soft ground, one hue for the whole page.
- **Sub-pages** (every Settings page past the home, a module's settings, an event's details; Calendar, Reminders, Contacts and Notes settings pages and their rows): a plain 24 dp
  `onSurfaceVariant` glyph, no container (`PlainIcon`).
- **Content rows** (a file, a list, a sheet's choice): `IconTile` or a plain glyph in the room's words colour.
- **App logos** are drawn once, in `docs/brand/`, and written to `res/drawable/` by
  `node docs/brand/system/assets.mjs` (`mark_<id>.xml` the tile, the birds, the
  launcher icons): never redraw one in Kotlin, never edit those files (skill `ownwing-icons`).
- **Switches** are `OwnWingSwitch`: the M3 `Switch` with a check in the thumb when on, like Pixel.
- **File types** (`files/ui/FileTypes.kt`): `FilesKind.icon()` is the symbol, in the room's colour; a type has no colour of its own.
  A folder takes the colour or emoji its owner gave it, a picture its thumbnail in a `small` rounded square.
- **Glyph sizes**: 18 dp in chips (`FilterChipDefaults.IconSize`), 20 dp in buttons (`ButtonGlyph`), 24 dp in icon buttons and rows.

## Each place (the iPhone's screens, the Pixel's idiom)

- **Hub** (Home, the same screen as the web's and the iPhone's: `.claude/skills/ownwing-design/references/home.md`): on the paint
  OwnWing's mark, the bell and the person, the date, the greeting on two lines, the search field with Owen on it; on the sheet the
  app library (`app/HubLibrary.kt`: logos of 64, names, unread badges, a tonal `Add an app`), then Today (what's next on its app's
  colour, the rest as a segmented list). Results replace the sheet.
- **Settings**: the profile card, a search bar, then segmented groups; each app a row with its logo; the pages past the home use plain glyphs.
- **Files** (Google Drive): navigation bar (My Drive, Shared, Recent, Starred; labels one line, `PlaceLabel`); a storage card with a
  `Meter`; the list header is a sort text button ("Name ↑", opens a `ModalBottomSheet`: Name, Modified, Size…, tap again flips
  the arrow) at the start and a list/grid `IconButton` at the end (no filter chips); the grid is cards on `ground` (a folder one
  line, a file its picture or kind tile over a name row); rows lead with `NodeGlyph`, `⋮` for actions; a picture grows into the viewer
  (`SharedTransitionLayout`, `FilesTransition.kt`); Scan and Save to OwnWing are bottom sheets with a drag handle (`LoadingIndicator` while saving);
  Search & AI and Files settings rows use `PlainIcon`, switches `OwnWingSwitch`; long press to select → floating toolbar (Share, Move, Delete, More); `FloatingActionButtonMenu`
  (Upload, New folder, Scan); the viewer edge to edge on black with an ink floating toolbar and light status icons.
- **Photos** (Google Photos): the grid edge to edge, 2 dp gaps, date headers `titleMedium`; memories in a carousel on top;
  albums as a grid of `extraLarge` rounded covers; people as circular faces; the viewer edge to edge on black with light status icons and an ink
  `HorizontalFloatingToolbar` (favourite toggling `Sym.FavoriteFill`, share, edit, info, delete, More); selection with a top bar
  counter and a floating toolbar; backup as a card where Mabel carries the photos home (`BackupPage`). **Action sheets** are
  `ModalBottomSheet`s (`PhotoActionSheet`: drag handle, `titleLarge` title): a row of `SheetTarget`s (tonal 56 dp circle over its
  label: Share link, Save to this phone, Move) where Google Photos has one, then `SheetRow`s with `PlainIcon` glyphs; the share
  link, move and file-as sheets and the viewer's More and Info are all that. A form that needs a keyboard and a yes (dates,
  place, caption, rename) is an `AlertDialog`; a destructive confirm carries its icon. **Places**: the map with a bubble (how many
  photos), a `SmallFloatingActionButton` (frame everything) and tonal zoom buttons (`PlacesOverlay`); pins are the cover photo
  in a circle with a count badge; a tap opens a bottom sheet of that place's photos (`PlaceSheet`). **More**: Library as a 2-column
  grid of tonal cards (Trash in the error tones), then segmented groups with plain glyphs. Settings pages: `PlainIcon` and `OwnWingSwitch`.
- **Notes** (Google Keep): a staggered grid of note cards (`surfaceContainerLow`, `large` shape, title `titleMedium`, the first lines,
  a pin) or a list (the person's choice); folders and tags as filter chips (All notes, Pinned, Locked, each folder: 18 dp outline
  glyphs, the room's paint when selected); the editor plain `surface` with a `HorizontalFloatingToolbar` of formatting tools above the
  keyboard; locked notes behind a fingerprint sheet; settings rows `PlainIcon` + `OwnWingSwitch`.
- **Calendar** (Google Calendar): month grid with today in a circle of paint, events as small tonal bars in their
  calendar's colour; Day/Week/Month/Year/List as a connected button group under the bar; the agenda list with date gutters.
  The create button is a `FloatingActionButtonMenu` (Event, Reminder; `OwnWingFabMenu` with a scrim; Reminder opens Reminders'
  new-reminder editor through `AppModel.pendingNewReminder`, and the menu only exists while Reminders is connected, else a plain
  "New event" FAB; from 600 dp a FAB with a drop-down). Event details and the editor lead each row with a `PlainIcon`
  (schedule, repeat, location_on, notifications, group, subject for the description, palette tinted with the calendar's
  colour); date and time are `AssistChip`s with 18 dp glyphs opening the M3 `DatePickerDialog` / `TimePickerDialog`.
- **Reminders** (Google Tasks): smart lists as a grid of tonal cards (Today, Scheduled, Flagged, All, Completed: an `IconTile`, the count in Gabarito); Today counts what is done, "2 of 5 done", in joined pieces, and
  ends on "That's today done"; a list's tasks with round checkboxes that fill in
  the list's colour with a spring; a quick-add bottom sheet; "Add list" is a row with a `PlainIcon` add. The editor is flat:
  title, details and URL as outlined fields (`FormSection` with a `PlainIcon` in the gutter), then chips with 18 dp glyphs
  for date, time (`InputChip`s opening the M3 pickers, a close on the chip clears them), repeat (opens the repeat rows),
  list and assignee (drop-downs), flag (`flag` becomes `FlagFill` when on) and priority.
- **Contacts** (Google Contacts): search bar, a profile card for "You", contacts under **sticky letter headers** (`titleMedium`
  in `primary`), 40 dp avatars, and a **fast-scroll thumb** (`FastScrollThumb`, `ui/Pim.kt`) on the end edge instead of an A–Z
  index: it fades in while scrolling and, dragged, grows and shows the current letter in a bubble. Detail: a 120 dp avatar,
  the name in `headlineMedium`, a row of **tonal circle buttons** with labels (Call, Message, Email, Map: 56 dp circles on
  `secondaryContainer`), then rows led by a `PlainIcon` on the first row of each kind (call, mail, location_on, link, cake,
  person, notes). The editor is flat like Google's: a 96 dp picture over "Add picture" (a tonal button with `add_a_photo`;
  on an existing contact it picks and uploads), then `FlatField` outlined fields in `FormSection`s led by person, work, call,
  mail, location_on, link, cake, group, label, notes glyphs, a label chip under each phone/email/address, "Add phone" /
  "Add email" `AddTextButton`s (20 dp plus), and Save as the top bar's filled `Button`.
- **Sign-in, lock, step-up**: sign-in is the house on its floor with Owen bringing the key, "Come on in", the fields on the sheet; the lock is
  Luna with her lantern (`FloorScene`); step-up a sheet with OwnWing's mark, its fields and one paint button; the biometric prompt is the system's.
- **The adaptive renderer** (`adaptive/ui/`): its blocks draw with these components (a `list insetGrouped` or
  `settings` → segmented groups; `row` → `OwnWingRow`; `segmented` → a connected button group; `tabs` → the
  navigation bar; `progress` → `LoadingIndicator` / `Meter`; `sheet` → `ModalBottomSheet`; `toast` → `Snackbar`), the document's
  tokens mapped to colour roles (`accent` → the room's paint as a fill and `primary` as words, `surface2` → `surfaceContainerHigh`, `ink2` → `onSurfaceVariant`).
  - **Icons**: `AdaptiveIcons.of(name)` is the outline Symbol; `AdaptiveIcons.filled(name)` its `…Fill` twin for a selected tab (the
    tab bar and its More sheet) and toggled states. A row's or detail's `iconColor` becomes a tonal pair (`tonalPair`/`tonal` in
    `Tokens.kt`: the colour's soft ground and its words colour) in an `IconTile` or `SettingsIcon` circle, never a saturated
    fill with a white glyph; a row's badge is the same pair. Glyphs: 18 dp in chips, 20 dp in buttons, 24 dp in icon buttons and rows.
    A `toggle` field is an `OwnWingSwitch`.
  - **Charts**: series without `colors` take the accent, then the named colours in the contract's order (`Tokens.named`); bars have 6 dp round tops (a stack rounds only its top segment); lines are 3 dp round; donuts are round-capped arcs with a
    gap; axis labels `labelSmall` `onSurfaceVariant`, gridlines 1 dp `outlineVariant`; tapping a point, bar or slice selects it
    (the rest dims) and shows its value in a `secondaryContainer` tooltip.
  - **richtext**: headings `headlineSmall` / `titleLarge` / `titleMedium`, text `bodyLarge`, a quote with a 4 dp `primary` bar,
    links in `primary`, code on `surfaceContainerHigh`, tables clipped to `large`. **document**: its page controls (zoom, page, save,
    share, print) are a standard `HorizontalFloatingToolbar` over the page (above it in a scrolling viewer); the page number chip is an
    inverse-surface pill at the top.

## Check it

Screenshot tests (Paparazzi, `app/src/test/…/*ShotsTest.kt`) for every place in light and dark, a 200 % font scale and
right-to-left (Arabic), and the emulator (`tools/scripts/agent/android-emu.sh`) for motion, gestures and edge to edge. Contrast
4.5:1 for text (roles guarantee it; check anything custom), TalkBack labels on every icon button.
