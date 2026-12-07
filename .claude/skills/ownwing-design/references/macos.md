# OwnWing on the Mac: the rules

How the Mac app (decision 0018; target `OwnWingMac` in `clients/ios`) looks and behaves. It draws the iPhone's
SwiftUI screens, so these rules say how a shared screen becomes a first-party Mac screen: the same places, groups,
rows and words as the iPhone, web and Android, in the Mac's own idiom. They come from Apple's Human Interface
Guidelines for macOS and Apple's WWDC25 sessions on the macOS 26 design (sources at the end), and from how Apple's
own Mac apps (Finder, Mail, Notes, Photos, Calendar, Contacts, Reminders, System Settings) lay things out.

The levers that apply most of this to every shared screen at once are in `brand.md` § 11. Use them before
writing a Mac branch in a screen; when a screen must differ, use `Platform.isMac` / `#if os(macOS)` and never
change what the iPhone draws.

## 1. Principles (Apple's "Designing for macOS")

1. **Pointer and keyboard first.** People work for long stretches with a keyboard and a pointer; touch on a Mac
   is brief. Controls keep the Mac's sizes and density.
2. **Use the large display: more content, fewer levels.** A comfortable information density; show related
   content side by side (a list beside its detail, an inspector) instead of pushing one screen after another
   when the window is wide enough.
3. **Windows are the person's.** They resize, hide, move and full-screen any window; never fight it (no fixed
   sizes, no critical controls at the bottom edge, which often sits below the screen).
4. **The menu bar holds every command.** Every toolbar item and contextual action is also a menu command, with
   the standard shortcut when one exists.
5. **System components, system appearance.** No custom window chrome, no custom sidebars or toolbars drawn by
   hand; dynamic system colours; the person's accent colour and sidebar size are respected.
6. **Liquid Glass is the control layer, never the content.** Glass is for the floating navigation and controls
   (sidebar, toolbar, popovers, transient controls); content uses the window background and the standard
   materials.

## 2. The window

- **Anatomy**: a frame (window controls and a toolbar) above the body. A bottom bar only for a small amount of
  status information, never for critical information or actions (an inspector holds more).
- **Size**: opens at 1180 × 780 (`.defaultSize`), works down to a 760 × 520 minimum with nothing clipped:
  centre toolbar items collapse into the system's overflow (never an overflow menu of our own), headers never
  slip under the toolbar.
- **New windows**: File › New Window (⌘N) opens another; the app never opens a new window by default.
- **Key and main**: the system draws the active window's controls in colour and the inactive ones in grey; don't
  redraw them. The app's "open this" commands speak to the key window (`AppModel.focus`).
- In text the person reads, a window is a "window", never a "scene".

## 3. The sidebar

- **What it is**: the app's places, at most two levels, short group titles ("Workspace", "More apps"), a
  disclosure for a long group. Nothing critical at its bottom.
- **macOS 26 look**: the sidebar floats as Liquid Glass above the content, which runs under it. OwnWing's window
  draws it with `glassEffect` over the window background (the system's `NavigationSplitView` sidebar can't host
  the apps' own navigation stacks without losing their environment; `clients/ios/Mac/MacWindow.swift`). Never an
  `NSVisualEffectView` sidebar material: it blocks the glass.
- **Rows**: the system's source list (`.listStyle(.sidebar)`). Its row height, text and glyph size follow the
  person's choice (System Settings › Appearance › Sidebar icon size: small, medium, large): never force a size.
- **Icons**: places (Home) use SF Symbols in the accent colour; apps use their marks (their identity, as the
  iPhone's Home and the web's sidebar do), at the glyph size of the row.
- **Selection**: the system's, in the person's accent colour (OwnWing blue when the accent is multicolour).
- **Hide and show**: a toolbar button and View › Hide Sidebar / Show Sidebar (⌃⌘S), the title reflecting the
  state; shown by default; it may hide by itself when the window gets narrow.
- **Width**: 220 by default (Finder and Mail's range is about 200–260).

## 4. The toolbar

- **Unified with the title bar**. The place's title at the leading edge: short (under 15 characters), never the
  app's name; a `navigationSubtitle` for a count, a path or a status (never a capsule of text).
- **Items**: symbols without borders (the system groups them on glass); text-labelled items separated with
  `ToolbarSpacer(.fixed)`; at most three groups; `ToolbarSpacer(.flexible)` between leading and trailing groups.
  Leading items stay put, centre items collapse into the overflow as the window narrows, trailing items always
  stay visible.
- **One primary action** at the trailing end, prominent (`.buttonStyle(.borderedProminent)`, tinted), e.g. New.
- **No tinted labels**: toolbar symbols take the system's label colour, not a module's accent (the content
  layer carries the colour); reduce toolbar backgrounds; status text has no glass behind it
  (`.sharedBackgroundVisibility(.hidden)`).
- **An app's tabs** (Photos' Home · Library · Memories · People · More) sit in the toolbar's centre as a
  segmented control (`TabView` on the Mac does this), never a bar along the bottom.
- **Search**: the toolbar's search field at the trailing edge (`.searchable(placement: .toolbar)` on the outer
  container), searching as the person types, suggestions first; `.searchToolbarBehavior(.minimize)` when search
  isn't central to the place. Home's search across the apps is that field on the Mac. Search inside a sidebar
  only filters the sidebar. ⌘F focuses it.
- **Back and Close** are the standard symbols, never the words.
- **Every toolbar item is also a menu command** (the toolbar can be hidden or customised).

## 5. Content

- **Margins**: 20 from the window's edges and between unrelated groups, 8 between related controls, 12 between a
  label and its control. A reading column (Home, a settings pane, a note) is centred, at most 720 wide.
- **Hierarchy**: the most important content at the top and leading side; group with space, then containers,
  then separators.
- **Type** (macOS has no Dynamic Type; default 13, minimum 10; prefer Regular, Medium, Semibold, Bold):

  | Style | Size | Weight | Leading |
  |---|---|---|---|
  | Large Title | 26 | Regular | 32 |
  | Title 1 | 22 | Regular | 26 |
  | Title 2 | 17 | Regular | 22 |
  | Title 3 | 15 | Regular | 20 |
  | Headline | 13 | Bold | 16 |
  | Body | 13 | Regular | 16 |
  | Callout | 12 | Regular | 15 |
  | Subheadline | 11 | Regular | 14 |
  | Footnote | 10 | Regular | 13 |
  | Caption 1 / 2 | 10 | Regular / Medium | 13 |

  SwiftUI's text styles give these on the Mac by themselves; a literal size goes through `Metrics.type(n)`, which
  maps the iPhone's size to this table. Home's greeting is the one hero larger than Large Title.
- **Lists of things** (files, notes, contacts, reminders): the Mac's list, full width, no inset cards; separators
  inset to the text; the selection kept highlighted while its detail shows; hover. Rows: single-line 28,
  two-line 40–44 (13 pt title, 11 pt secondary), a 16–20 pt icon. A section header 11 pt semibold secondary.
- **Data with columns** (Files' list view): a `Table` with sortable (click a heading, again to reverse) and
  resizable columns, noun headings in title case, alternating row backgrounds for long tables; an outline for
  folders inside folders.
- **Settings-like screens**: `GroupedList` (a grouped `Form`): 13 pt rows with the control at the trailing
  edge (a switch, a pop-up menu, a value in secondary text), a 20 pt `IconChip`, an 11 pt footer under the box.
- **Empty states**: centred in the content area (`ContentUnavailableView` / `MessageView`), 13 pt.
- **Colour**: dynamic system colours and OwnWing's `Palette` tokens (with light, dark and increased-contrast
  variants); never colour alone for meaning; the person's accent colour wherever the system uses it.

## 6. Controls

- **Buttons**: push buttons (`.bordered`); the one default action `.borderedProminent`, answering Return; Cancel
  answers Escape and ⌘.; a destructive action is red and never the default; a title that opens another window or
  asks more ends with "…". Sizes through `.controlSize` (mini, small, regular, large, and the extra-large for the
  most important action only): never a hard-coded height (macOS 26 made the sizes slightly taller). Mini to
  medium are rounded rectangles, larger ones capsules. A help button: one per window, a lower corner.
- **Text fields**: the Mac's (`.roundedBorder` in forms, or a screen's own well at `Metrics.controlHeight`); a
  label beside or above, the placeholder an example, secure fields for secrets; sized to the text expected;
  stacked fields evenly spaced at one width.
- **Segmented controls, pop-up menus, switches, steppers, sliders**: the system's (`SegmentedPicker` draws the
  system's on the Mac; a 2–5-way choice), at `.regular` size; a switch in a grouped form `.small` (as System
  Settings draws them), and `.small` for everything in a dense inspector.
- **Concentric corners**: a control inside a container takes a concentric corner (`.rect(corner:
  .containerConcentric)`), never a radius that fights the container's.

## 7. Sheets, popovers, alerts

- **Sheets** are modal over their window: a reasonable default size for their content (a form 420–560 wide),
  resizable when the content can grow, 20 inside; Cancel and Done (or the action's name) at the bottom trailing,
  Done the default; Back only inside a multi-step flow, never all three together; one sheet at a time. A long or
  complex task gets its own window instead; a full-screen thing (the photo viewer) a large sheet
  (`macCover()`).
- **Popovers** for a small amount of information or control, as big as their content, the arrow on what opened
  them, closed by a click outside without losing the work; never for warnings; one at a time.
- **Alerts** for warnings and destructive confirmations, with the destructive button named for its action.

## 8. Menus and the menu bar

- **The menu bar**: OwnWing (About OwnWing, Settings… ⌘,, Your Account…, Services, Hide, Hide Others, Show All,
  Sign Out of OwnWing, Quit ⌘Q), File (New Window ⌘N, Close ⌘W), Edit (the standard ones), View (Show/Hide
  Sidebar ⌃⌘S, Show/Hide Toolbar, Enter Full Screen), Go (Home ⌘1, each app ⌘2…), Window (Minimize, Zoom, the
  open windows), Help. A View, a Window and a Help menu always exist. Disable what isn't available now, never
  hide it.
- **Standard shortcuts** keep their meaning (⌘, ⌘N ⌘W ⌘Q ⌘Z ⇧⌘Z ⌘C ⌘V ⌘A ⌘F ⌘G ⌘H ⌘M Esc ⌘.); custom ones only for
  frequent commands, with ⌘ as the main modifier; Full Keyboard Access works (every control reachable by Tab,
  the focus ring the system's).
- **Contextual menus** on rows (Open, Open in New Window, Rename, Share, Delete…), the same commands as the
  toolbar and the menu bar; icons in a single leading column.
- **The menu bar extra** (an extension's live activity, e.g. Pomodoro's timer): a symbol and a short counter in
  the menu bar, and a **menu** under it (the title and counter as its first line, its controls as items, Open
  …), not a popover; it shows only while something is live.

## 9. Settings

- **OwnWing › Settings… (⌘,)** only; no settings button in a window's toolbar (Home's avatar, part of Home's
  content on every system, opens it too).
- **A Settings window with a toolbar of panes** (the Settings scene's `TabView`), not customisable, always
  showing the active pane; its title is the pane's name; minimise and zoom dimmed; it reopens the pane last
  viewed. Panes in the iPhone's order: Account, Apps, General, People (admins), Server. Each pane a
  `GroupedList` that pushes the iPhone's own pages, resizing with `.windowResizeAnchor(.top)`.
- What the system already sets (accessibility, scrolling, appearance of the whole Mac) is never duplicated.

## 10. Check it

`tools/scripts/agent/mac.sh mac-shot --route <route> [--dark]` at the default size and with
`OWNWING_DEV_WINDOW=900x600`, every part (Home, each app's main screen and a detail, Settings, sign-in,
Pomodoro and its menu-bar item), beside the matching Apple app: Files ↔ Finder, Notes ↔ Notes, Photos ↔ Photos,
Calendar ↔ Calendar, Contacts ↔ Contacts, Reminders ↔ Reminders, Settings ↔ System Settings. Then the iPhone
(`mac.sh sim`) to prove it didn't change.

## Sources

Apple Human Interface Guidelines (read 2026-12-06): Designing for macOS, Windows, Sidebars, Toolbars, Split
views, Search fields, The menu bar, Layout, Typography, Lists and tables, Buttons, Settings, Sheets, Popovers,
Text fields, Color, Materials, Keyboards (developer.apple.com/design/human-interface-guidelines/…). WWDC25:
"Build a SwiftUI app with the new design" (323), "Build an AppKit app with the new design" (310), "What's new in
SwiftUI" (256).
