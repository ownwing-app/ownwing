# Home: one screen on every system

Read when changing OwnWing's start page (`/`: `apps/auth/web/src/Home.tsx`), the iPhone's hub
(`clients/ios/OwnWing/App/HubView.swift`, `HubLibrary.swift`) or Android's (`app/HubScreen.kt`, `HubLibrary.kt`). They
are one screen: the same parts, order, words and behaviour. Change the three together and compare their pictures.

## What it holds

OwnWing's own room: the greeting on the pale blue wall (`--blue-soft`, ink on it), the rest on one sheet (`surface`, its top
corners 28) that runs to the bottom and scrolls with the page.

1. **The top row**, on the wall: the logo and "OwnWing" (the logo alone on phones), the bell, the avatar. No search
   button, no sidebar, no tab bar.
2. **The date** (`Monday, December 7`), then **the greeting** in the display face: one line on wide screens (`Good
   morning, Alice`, 72 at most), two on phones (`Good morning` / `Alice`, 44), smaller when a word needs it, never
   wrapped: the greeting of the hour (night before 5, morning before 12, afternoon before 18, evening after) and the
   first name. Read aloud as one sentence.
3. **Search**: `Search your apps`, a white field on the wall, the page's own. From 2 characters (trimmed; 250 ms after
   the typing stops) the **results** take the place of everything on the sheet: OwnWing's `GET /api/search?q=&limit=5`
   (`packages/contracts/workspace/README.md` § Search), one group per app in the apps' order, headed by its logo and
   name; a row is a thumbnail or the logo, a title and a subtitle. `Searching…`, `No results for “{query}”`, a footer
   `Not searched: {apps}`. A tap opens the hit: the web its address, a phone the app's module there, else the browser.
4. **Owen**, with the key: on wide screens 212 tall, standing on the sheet's edge at the end; on phones 62 tall,
   standing on the search field at the end, beside the first name (which keeps 104 clear for him). Asleep before 5.
   He is a picture: no label, no tap.
5. **The app library** (`Your apps`), first on the sheet.
6. **Today**, only when there is something: beside the library on wide screens (344), under it on phones.

Nothing else: no quick actions, recent files, memories or tagline. Protected sites are in Settings › Single sign-on, not
here.

## The app library

Every app as its real logo (`ownwing-icons`), the same size, its name under it. The library comes before Today
everywhere, so an app never moves because the day changed.

- **Order**: Photos, Files, Calendar, Notes, Contacts, Reminders, the extensions in the launcher's order, then
  `Settings` (its own logo, a gear on `#A9C4FF`).
- **Sizes**: logos 88 with names at 16 on wide screens, as many a row as fit; logos 64 with names at 13 on phones, four a
  row. The first and last logo of a row stand on the page's edges, in line with the heading. A name takes two lines at
  most. Large text on a phone: three a row, then two.
- **The badge**: the app's own unread notifications (`apps[].unread` of `GET /api/notifications?limit=0`), an ink disc with a
  line of the sheet's colour around it on the logo's top corner; none at 0, `99+` above 99. Read aloud `Photos, 3 unread`.
- **`Add an app`**: a small button at the end of the heading, to Community apps (`https://ownwing.app/apps/`).
- An app that can't be used yet (a phone still connecting, failing, or not set up) is dimmed and stays tappable. An
  extension without an icon shows its first letter on its colour.
- No apps: `No apps yet. Your OwnWing admin chooses which apps you get.` under the heading, then Settings.

## Today

`GET /api/hub`. **Next**: a card in its app's colour with ink on it: the first event still to come, else the first
reminder: `Next`, its time large, its title, its subtitle (on phones the words at the start, the time at the end). Under
it the rest of the day in the server's order, four at most: the app's logo (36), the title, the subtitle, the time at the
end (`All day`, `Overdue`, `Today` for a reminder without a time); then `{n} more today`. A tap opens the item.

## Arriving

Once per session (the page loads; a phone's app opens or someone signs in), never when coming back: the date and the
greeting rise (from 0 and 80 ms), then the field (160); Owen lands at 300; the logos land one after the other from 240, 40 ms
apart, with the spring; Today rises at 500. Everything can be tapped while it plays. Reduced motion: one 200 ms fade.

## Look at it

The three draw the same data: Alice Martin, Monday 2026-12-07 9:00 UTC, `packages/contracts/auth/hub.json`,
`search.json` (the query "lease"), the six core apps and Pomodoro.

- Web: `apps/auth/web/scripts/home-shots.mjs` (after `npm run build`).
- iPhone: `tools/scripts/agent/mac.sh sim --route hub` (`--dark`; `hub/search-<text>`).
- Android: the `Hub*ShotsTest` scenes (`tools/scripts/agent/android.sh recordPaparazziDebug --tests 'app.ownwing.Hub*ShotsTest'`).
