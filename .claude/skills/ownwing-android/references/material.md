# OwnWing on Android: Material 3 Expressive

The Android app is **Google's Material 3 Expressive**, in OwnWing's colours: it should feel like a
Pixel app (Google Photos, Files by Google, Google Calendar, Contacts, Settings on Android 16), not an
iPhone app drawn in Compose. The iPhone keeps Apple's design (`ownwing-design`); the two apps have the
same screens, the same words and the same features (`tools/agent/parity.md`), each in its platform's idiom.
Decision: `tools/agent/decisions/0012-android-material-expressive.md`.

**Never on Android:** grey grouped backgrounds with white inset cards (`systemGroupedBackground`),
trailing chevrons on rows, iOS segmented controls, outlined grey search boxes, Apple's label greys
(`#3C3C43` alphas), centred iOS-style titles, sheets with a "Done" in the corner, SF-style toasts.

## Foundation (`app/src/main/java/app/ownwing/ui/`)

| Piece | What | Where |
|---|---|---|
| Theme | `OwnWingTheme(module, content)`: `MaterialExpressiveTheme` with the app's `ColorScheme`, `OwnWingType`, `OwnWingShapes` and `MotionScheme.expressive()` | `ui/Theme.kt` |
| Colour | a full tonal `ColorScheme` (light and dark) generated from a **seed**: OwnWing blue `#1068F0` for the hub, Settings and OwnWing; each module its own (`ModuleSeed`: Files `#5B6CFF`, Photos `#FF8A3D`, Notes `#BF4E0A`, Calendar `#C8282E`, Reminders `#008474`, Contacts `#5B6983`; an extension its `launcher.color`). Style **Fidelity** (the primary stays the brand colour; surfaces get only a faint tint). Settings › Appearance › *Wallpaper colours* (Android 12+, off by default) uses `dynamicLight/DarkColorScheme` instead, for every app | `ui/Theme.kt`, `ui/Seeds.kt` |
| Type | **Google Sans Flex** (variable, OFL, `res/font/`; until it's added, `FontFamily.Default`), on M3's type scale plus the **emphasized** styles (`displayLargeEmphasized` … `labelSmallEmphasized`, heavier weight for titles, numbers and the hub's greeting). Body text stays 16 sp. Numbers that change use `fontFeatureSettings = "tnum"` | `ui/Type.kt` |
| Shape | M3 Expressive's scale: extraSmall 4, small 8, medium 12, large 16, largeIncreased 20, extraLarge 28, extraLargeIncreased 32, extraExtraLarge 48 dp; buttons and chips fully round; `MaterialShapes` (`Cookie9Sided`, `Clover4Leaf`, `Sunny`, `Pill`, `Arch` …) for avatars, today's date, the selected place and empty-state art, used sparingly | `ui/Shapes.kt` |
| Motion | `MotionScheme.expressive()` springs everywhere (spatial for movement, effects for colour and alpha); shape morph on press (buttons, FAB, icon buttons); predictive back on (`android:enableOnBackInvokedCallback="true"`); shared elements from a grid cell to its viewer (Photos, Files' images) with `SharedTransitionLayout` | |
| Edge to edge | `enableEdgeToEdge()`, transparent system bars, icons light or dark from the surface under them (a black viewer gets light icons); content pads with `WindowInsets`, nothing hides under the bars | `MainActivity.kt` |
| Sizes | window size classes (`currentWindowAdaptiveInfo()`): compact = a phone, medium/expanded = a foldable or tablet. Medium and up: a `NavigationRail` (or `WideNavigationRail`) instead of the bottom bar, and list-detail panes (`ListDetailPaneScaffold`, `material3-adaptive`) where the iPhone has a list and a detail (Files, Notes, Contacts, Settings) | |

Colour roles, not colours: `surface` (the screen), `surfaceContainerLow/…/Highest` (groups, cards,
search bar, sheets), `primary`/`onPrimary` (the one main action), `primaryContainer`/`secondaryContainer`/
`tertiaryContainer` (tonal fills: selected chips, icon tiles, FABs), `onSurfaceVariant` (secondary
text), `outlineVariant` (dividers, rarely needed), `error`. No hex in a screen; a module's
`ModuleLook` exists only for brand marks (`AppMark`) and the adaptive renderer's colour tokens.

## Components: the OwnWing set (`ui/Components.kt`, `ui/Lists.kt`, `ui/Bars.kt`)

| Need | Use | Not |
|---|---|---|
| A root screen's title | `LargeFlexibleTopAppBar` (title, optional subtitle: "Friday, December 4"), collapsing to a small bar on scroll (`exitUntilCollapsedScrollBehavior`); the account avatar (32 dp, the person's photo or initial on `primaryContainer`) as the last action | an iOS large title over a grey page |
| A pushed screen | `TopAppBar` (start-aligned title) with the back arrow; `MediumFlexibleTopAppBar` when the title is long | centred titles |
| Search | M3 `SearchBar` / `DockedSearchBar` (a 56 dp pill on `surfaceContainerHigh`, leading search icon, trailing avatar or filter), expanding to its results; under the greeting on the hub and the title of each module's home | an outlined text box |
| Groups of rows | **segmented lists** (Android 16 Settings): each row is its own `surfaceContainer` (light: `surfaceContainerLowest` on `surfaceContainer` screen) tile, 2 dp apart, the group's outer corners `largeIncreased` (20 dp), inner corners `extraSmall` (4 dp); a section header in `titleSmall` `primary` above. `OwnWingGroup { item { … } }` | grey page with white inset cards and hairlines |
| A row | `ListItem`-shaped `OwnWingRow`: leading 40 dp **icon tile** (a rounded square, `large` shape, `primaryContainer` with an `onPrimaryContainer` glyph; Settings' rows a coloured circle like Android 16), headline `bodyLarge`, supporting `bodyMedium onSurfaceVariant`, trailing a value, a `Switch`, a count badge or a `⋮` `IconButton`. Rows are 56/72/88 dp tall (one, two, three lines); tap gives the ripple; no chevrons | chevrons, 44 pt iOS rows |
| An app's mark (Home, search results, a launcher tile) | the app's gradient and glyph in the launcher's **circle** (`ModuleMark`, `ExtensionMark`, `MarkImage`), as Android's launcher masks icons | the iPhone's squircle |
| The main action | a **FAB**: `ExtendedFloatingActionButton` with icon + label ("New note") that shrinks to the icon on scroll (`expanded = !scrolling`); several create actions: `FloatingActionButtonMenu` (Files: Upload, New folder, Scan; Calendar: Event, Reminder) | a lone round "+" |
| Switching views (Day/Week/Month, Grid/List) | a **connected button group** (`ButtonGroup` with `ToggleButton`s) or `FilterChip`s | iOS segmented control |
| Actions on a selection, an editor's tools, a viewer's tools | `HorizontalFloatingToolbar` (vibrant colours in a viewer, standard elsewhere), at the bottom, above the navigation bar | a bottom sheet of icons |
| Tags, filters | `FilterChip` (selected: `secondaryContainer` with a check), `AssistChip` for an action, `InputChip` for people and tokens | coloured text pills |
| Navigation between a module's places | `ShortNavigationBar` / `NavigationBar` (3–5 places, icon + label, the selected one in a pill indicator); medium+ widths a `NavigationRail`; the module's FAB sits in the rail's header there | iOS tab bars with tinted icons only |
| Loading | `LoadingIndicator` (the morphing shape) for a screen or a pull to refresh (`PullToRefreshBox` with `PullToRefreshDefaults.LoadingIndicator`); `LinearWavyProgressIndicator` / `CircularWavyProgressIndicator` for a known amount (upload, backup, storage) | a spinner over a grey box |
| Choosing among few | `ModalBottomSheet` with a drag handle, a title and rows; a dialog (`AlertDialog`, `BasicAlertDialog`) only to confirm something destructive, with its icon | iOS action sheets |
| A date or time | `DatePickerDialog`, `DateRangePicker`, `TimePicker` (dial or input) | wheels |
| Feedback | `Snackbar` (with **Undo** after a delete, move or archive), from the screen's `SnackbarHost` | toasts |
| Many items to browse | `HorizontalMultiBrowseCarousel` / `HorizontalUncontainedCarousel` (Photos' memories and albums), `LazyVerticalGrid`/`LazyVerticalStaggeredGrid` | a vertical stack of big cards |
| Empty | a centred `MaterialShapes` illustration (a 112 dp shape on `secondaryContainer` with the glyph), `headlineSmall` title, `bodyMedium` text, a `FilledTonalButton` | grey "No items" text |
| Avatars, people | 40 dp circles (`primaryContainer`, initials `titleMedium`), the person's photo when there is one; their own colour per person from the seed's tertiary tones | |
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
- **Settings home icons** (`SettingsIcon(symbol, SettingsHue.Blue)`): a 40 dp **circle** with a tonal fill and a 24 dp
  outline glyph in its on-colour, as in Android 16 Settings. The eight hues (Blue, Green, Yellow, Pink, Purple,
  Teal, Orange, Grey) come from fixed seeds through Material Color Utilities (`SettingsHue` in `ui/Seeds.kt`): light
  container tone 90 / glyph tone 10, dark container tone 30 / glyph tone 90. With *Wallpaper colours* on they are
  the dynamic scheme's primary, secondary and tertiary containers. Adjacent rows take different hues.
- **Sub-pages** (every Settings page past the home, a module's settings, an event's details; Calendar, Reminders, Contacts and Notes settings pages and their rows): a plain 24 dp
  `onSurfaceVariant` glyph, no container (`PlainIcon`).
- **Content rows** (a file, a list, a sheet's choice): `IconTile`, a 40 dp circle in `primaryContainer` /
  `secondaryContainer` (or a file type's tonal pair, `typeTone`) with the `on…` glyph; the M3 `large` shape only on
  bigger tiles. No gradients, no squircle radius ratio.
- **App marks** (`ModuleMark`, `AppMark`, `OwnWingMark`; a web app or extension with a letter): drawn as Android
  adaptive icons: the brand gradient full-bleed, clipped to a **circle** (Pixel's launcher mask), the glyph at 0.82 of
  the tile so it clears the edge. The brand colours stay (they are the launcher icons' colours). On the hub they are
  60 dp over their label like a launcher's grid (`AppTile`, no tile behind them); in Settings' Apps group 40 dp.
- **Switches** are `OwnWingSwitch`: the M3 `Switch` with a check in the thumb when on, like Pixel.
- **File types** (Files, one language as in Drive, `files/ui/FileTypes.kt`): `FilesKind.icon()` is the
  symbol (folder, image, movie, audio_file, picture_as_pdf, description, table_chart, slideshow, code, folder_zip, draft) and
  `typeTone` its tonal pair. In a row (`NodeGlyph`): a folder is the plain `onSurfaceVariant` folder glyph (its own colour or emoji
  when given), a picture its thumbnail in a `small` rounded square, anything else the symbol on a 40 dp tonal circle. No `large` squircle.
- **Glyph sizes**: 18 dp in chips (`FilterChipDefaults.IconSize`), 20 dp in buttons (`ButtonGlyph`), 24 dp in icon buttons and rows.

## Each place (the iPhone's screens, the Pixel's idiom)

- **Hub** (Home, the same screen as the web's and the iPhone's: `.claude/skills/ownwing-design/references/home.md`):
  `surface`; the greeting ("Good morning, Alice", `headlineLarge` emphasized) with the avatar at the end of its row and the
  date alone under it; the search bar ("Search your apps"), whose results (one segmented group per app, from OwnWing)
  replace what follows; *Today* (a segmented group, at most 5); *Apps* as one grid of tiles (4 columns, 6 from 600 dp).
  Nothing else: no quick actions, carousels or cards.
- **Settings**: Android 16's: a profile card on top (large avatar in a `Cookie9Sided` shape, name, `username`), a search bar,
  then segmented groups whose rows lead with `SettingsIcon` circles in varied hues; each app a row with its circular app mark; the pages past the home use plain glyphs.
- **Files** (Google Drive): navigation bar (My Drive, Shared, Recent, Starred; labels one line, `PlaceLabel`); a storage card with a
  wavy progress; the list header is a sort text button ("Name ↑", opens a `ModalBottomSheet`: Name, Modified, Size…, tap again flips
  the arrow) at the start and a list/grid `IconButton` at the end (no filter chips); the grid is outlined `OutlinedCard`s (a folder one
  line, a file its picture or kind tile over a name row); rows lead with `NodeGlyph`, `⋮` for actions; a picture grows into the viewer
  (`SharedTransitionLayout`, `FilesTransition.kt`); Scan and Save to OwnWing are bottom sheets with a drag handle (`LoadingIndicator` while saving);
  Search & AI and Files settings rows use `PlainIcon`, switches `OwnWingSwitch`; long press to select → floating toolbar (Share, Move, Delete, More); `FloatingActionButtonMenu`
  (Upload, New folder, Scan); the viewer edge to edge on black with a vibrant floating toolbar and light status icons.
- **Photos** (Google Photos): the grid edge to edge, 2 dp gaps, date headers `titleMedium`; memories in a carousel on top;
  albums as a grid of `extraLarge` rounded covers; people as circular faces; the viewer edge to edge on black with light status icons and a
  vibrant `HorizontalFloatingToolbar` (favourite toggling `Sym.FavoriteFill`, share, edit, info, delete, More); selection with a top bar
  counter and a floating toolbar; backup as a status pill under the bar with a wavy progress. **Action sheets** are
  `ModalBottomSheet`s (`PhotoActionSheet`: drag handle, `titleLarge` title): a row of `SheetTarget`s (tonal 56 dp circle over its
  label: Share link, Save to this phone, Move) where Google Photos has one, then `SheetRow`s with `PlainIcon` glyphs; the share
  link, move and file-as sheets and the viewer's More and Info are all that. A form that needs a keyboard and a yes (dates,
  place, caption, rename) is an `AlertDialog`; a destructive confirm carries its icon. **Places**: the map with a bubble (how many
  photos), a `SmallFloatingActionButton` (frame everything) and tonal zoom buttons (`PlacesOverlay`); pins are the cover photo
  in a circle with a count badge; a tap opens a bottom sheet of that place's photos (`PlaceSheet`). **More**: Library as a 2-column
  grid of tonal cards (Trash in the error tones), then segmented groups with plain glyphs. Settings pages: `PlainIcon` and `OwnWingSwitch`.
- **Notes** (Google Keep): a staggered grid of note cards (`surfaceContainerLow`, `large` shape, title `titleMedium`, the first lines,
  a pin) or a list (the person's choice); folders and tags as filter chips (All notes, Pinned, Locked, each folder: 18 dp outline
  glyphs, a check when selected); the editor plain `surface` with a `HorizontalFloatingToolbar` of formatting tools above the
  keyboard; locked notes behind a fingerprint sheet; settings rows `PlainIcon` + `OwnWingSwitch`.
- **Calendar** (Google Calendar): month grid with today in a `primary` circle, events as small tonal bars in their
  calendar's colour; Day/Week/Month/Year/List as a connected button group under the bar; the agenda list with date gutters.
  The create button is a `FloatingActionButtonMenu` (Event, Reminder; `OwnWingFabMenu` with a scrim; Reminder opens Reminders'
  new-reminder editor through `AppModel.pendingNewReminder`, and the menu only exists while Reminders is connected, else a plain
  "New event" FAB; from 600 dp a FAB with a drop-down). Event details and the editor lead each row with a `PlainIcon`
  (schedule, repeat, location_on, notifications, group, subject for the description, palette tinted with the calendar's
  colour); date and time are `AssistChip`s with 18 dp glyphs opening the M3 `DatePickerDialog` / `TimePickerDialog`.
- **Reminders** (Google Tasks): smart lists as a grid of tonal cards (Today, Scheduled, Flagged, All, Completed: icon in a
  `MaterialShapes` shape, the count `headlineMedium` emphasized); a list's tasks with round checkboxes that fill in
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
- **Sign-in, lock, step-up**: the OwnWing mark in a `Cookie9Sided` on `primaryContainer`, `displaySmall` title, a full-width
  `Button` (`ButtonDefaults.MediumContainerHeight`); the biometric prompt is the system's.
- **The adaptive renderer** (`adaptive/ui/`): its blocks draw with these components (a `list insetGrouped` or
  `settings` → segmented groups; `row` → `OwnWingRow`; `segmented` → a connected button group; `tabs` → the
  navigation bar; `progress` → `LoadingIndicator` / wavy; `sheet` → `ModalBottomSheet`; `toast` → `Snackbar`), the document's
  tokens mapped to colour roles (`accent` → `primary`, `surface2` → `surfaceContainerHigh`, `ink2` → `onSurfaceVariant`).
  - **Icons**: `AdaptiveIcons.of(name)` is the outline Symbol; `AdaptiveIcons.filled(name)` its `…Fill` twin for a selected tab (the
    tab bar and its More sheet) and toggled states. A row's or detail's `iconColor` becomes a tonal pair (`tonalPair`/`tonal` in
    `Tokens.kt`: the colour's hue at tone 90/10 light, 30/90 dark) in an `IconTile` or `SettingsIcon` circle, never a saturated
    fill with a white glyph; a row's badge is the same pair. Glyphs: 18 dp in chips, 20 dp in buttons, 24 dp in icon buttons and rows.
    A `toggle` field is an `OwnWingSwitch`.
  - **Charts**: series without `colors` take the scheme's primary, tertiary, secondary, then the primary's hue turned in 60-degree
    steps; bars have 6 dp round tops (a stack rounds only its top segment); lines are 3 dp round; donuts are round-capped arcs with a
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
