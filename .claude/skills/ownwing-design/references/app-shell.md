# The app shell: one frame for every web app

Read when changing an app's frame on the web, or a settings screen. The sizes are in
`docs/brand/system/shell.css`; each app writes the markup in its `shell.tsx` (Files' is the reference). An
extension drawn from screen data gets it from the renderer (`packages/sdk/react`), and never draws its own.

## Wide (from 768)

Everything of the frame sits straight on the wall: no cards, no pills round it.

1. **Top row**: the app's logo (46) and its name, a link to the app's first page, with the sidebar's toggle
   beside it; then, at the end, the app's own tools if it has any, **search** (a white capsule, `/` focuses it,
   Escape clears) and the **bell** with its unread count.
2. **Sidebar**: the main action first (a white capsule with an ink outline: New), then the places in groups (a small title above every
   group but the first), the open one an ink capsule that slides; a count at the item's end; the app's extras
   (Files' storage); **you at the foot**, which opens the account menu.
3. **The page**: its title large on the wall with one line beside it (a count, a status) and the page's
   tools at the end; then the sheet, to the bottom of the window.

### Open and close

The toggle and `⌘\` / `Ctrl+\` switch it ("Hide the sidebar" / "Show the sidebar", `aria-expanded`,
`aria-controls="sidebar"`). The choice is the browser's, `localStorage["ownwing-sidebar"]`, written to
`<html data-sidebar>` before the first paint; with none, open from 1100. Closed it is a rail of icons. Resting a
pointer on the rail for 150 ms, or keyboard focus, **peeks** it open over the sheet; it closes 250 ms after the
pointer leaves, on Escape, or once a place is chosen, and never changes the stored choice.

### The avatar and its menu

Initials on an ink circle (white with ink by night). The menu, the same in every app and on the phones: who
you are, the app's own items, **Settings**, its extras (Keyboard shortcuts), **Your OwnWing account** ↗, **All apps** ↗,
a line, **Sign out** in `danger`.

## Phones (under 768)

- **Header** on the wall: the logo and the name, then search (the field takes the logo's place), the bell, the avatar.
- The title at 40, the sheet under it.
- **Tab bar**: a floating bar in the header's pale colour (light by day, deep at night; ink icons), at most four places and **More** (a sheet with the rest, in the sidebar's
  groups); the open one is a drop of the app's colour with its word. The main action is a round button in
  the app's colour beside it.

## OwnWing in the frame

OwnWing's own pages (`apps/auth/web`) are a room too, in `blue-soft`:

- **Home** has no sidebar and no wall around it: [home.md](home.md).
- **Settings** has the shell: search "Search settings, apps and people" (Enter opens the first, the arrows
  move); the places Apps, Notifications, Your account, Sign-in & security; for admins People & groups, Single
  sign-on, Activity; then General, Server. The phone's bar: Apps, Notifications, Your account, Sign-in &
  security, More.
- **The door** (sign-in, setup, an invite, a consent) and errors: [brand-moments.md](brand-moments.md).

A place added here is added to the iPhone and Android in the same change.
