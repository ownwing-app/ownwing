# Notifications: one inbox and a place in every app, on every system

Read when changing the notifications screens: the inbox reached from Home, an app's own
Notifications place, Settings › Notifications, the alerts. The data is one server answer
(`packages/contracts/notifications/README.md`); why it is shaped this way:
`tools/agent/decisions/0019-notifications.md`. The web, the iPhone and Android draw the same
parts, order and words, each in its own look (Android: Material 3 Expressive). Change them together (`tools/agent/parity.md` § Notifications).

## Where it lives

- **The inbox.** Home has a bell at the end of its top row (beside the avatar), and so has every web page's top row, with the unread count as a badge (`99+`
  above 99; none at 0). It opens the inbox: the web's `/notifications` on OwnWing (a place in its sidebar
  too, `Notifications`), the phones' Notifications screen pushed from Home. Its title is `Notifications`.
- **Each app's place.** Each app has its own `Notifications`: the web apps the bell in the top row, with
  its unread count; each phone module a tab where it
  has a tab bar, else a bell in its top bar opening the screen. It is the inbox with one app only: the same rows and actions.
  An extension drawn from screen data gets it from the host (the web renderer's frame, the phones'
  extension host), not from its own screens.
- **Settings › Notifications** (OwnWing's Settings on every system, under General).

## The list

1. **Toolbar**: `Mark all as read` (only when something is unread) and `Clear all` (only when the
   list isn't empty; asks first: `Clear all notifications?`, `They're removed for good.`, buttons
   `Clear` and `Cancel`). The web puts them at the end of the title, on the paint; the iPhone in
   the toolbar (a `…` menu on the iPhone); Android in the top app bar's overflow.
2. **Sections by day**, newest first: `Today`, `Yesterday`, then the date in the person's language
   (weekday, day and month; the year only when it isn't this year).
3. **Within a day, an app's notifications stand together** (apps ordered by their newest one); the logo on
   each row says whose it is, so there are no app headings.
4. **A row**: the app's logo (38; OwnWing's own for `ownwing`), the title (15 semibold, two
   lines at most), the body under it (15 regular, secondary, three lines at most), the time at the
   end of the title line (`2:14 PM`, 13 secondary). Unread: a dot on the logo's corner
   and the title in bold; read: neither. Actions, when there are any, under the body as
   small bordered buttons. A tap opens the notification and marks it read: the web goes to its
   address (a new page for another app), the phones open the app's module at it the way
   they open a search hit, else the browser. Swipe (phones) or a hover button (web:
   `Clear`) removes one; the phones' leading swipe is `Mark as read`.
5. **Empty**: Owen, `No notifications`, and under it `When your apps have something to tell
   you, it shows up here.` (in an app's place the same words).
6. **Paging**: 50 at a time; the next page loads as the end comes into view (`next`).

## Alerts

- **Web**: while any OwnWing page (OwnWing's own or an app's) is open, it asks every 60 s for what's
  new (`since` the newest it showed) and shows a browser notification for each new unread one (its
  title and body, the app's name as the notification's title prefix, `tag` = the notification's id so
  two tabs show it once; a click focuses the page and opens it). Only after the person turned alerts
  on: a quiet banner at the top of the list, `Get alerts on this computer?` with `Turn on` and
  `Not now` (hidden for good after either, or when the browser already said yes or no), and the same
  switch in Settings › Notifications. Never asked on load.
- **iPhone**: while open, every 60 s; in the background, `BGAppRefreshTask` (iOS decides when).
  New unread ones since the last look become local notifications (`UNUserNotificationCenter`; at most
  five a time, then one `{count} more notifications`); a tap opens the notification. Permission asked
  from Settings › Notifications' switch or the inbox banner (`Get alerts on this iPhone?`), never at
  launch. The app icon's badge is the unread count.
- **Android**: while open, every 60 s; in the background, WorkManager every 15 minutes. Each app is a
  notification channel (its name); `POST_NOTIFICATIONS` asked from the same switch or banner
  (`Get alerts on this phone?`).

## Settings › Notifications

1. `Alerts on this device` (web: `Alerts on this computer`): a switch; footer `OwnWing checks for new
   notifications while it's open, and on phones in the background.` When the system refused, the
   switch is off and the footer says `Alerts are turned off in your browser's settings.` (phones: `…in
   the system's Settings.` with a button `Open Settings`).
2. `Apps`: every app that may notify the person (OwnWing first), its mark (29) and name, a switch.
   Footer: `An app that's off sends you nothing. What it sent before stays until you clear it.`

## Words (the same everywhere)

`Notifications`, `Mark all as read`, `Clear all`, `Clear all notifications?`, `They're removed for
good.`, `Clear`, `Cancel`, `Mark as read`, `Today`, `Yesterday`, `No notifications`, `When your apps
have something to tell you, it shows up here.`, `Get alerts on this computer?` / `…this iPhone?` /
`…this phone?`, `Turn on`, `Not now`, `Alerts on this device`, `Alerts on this
computer`, `Apps`, `{count} unread` (the bell's accessible label: `Notifications, {count} unread`),
`{count} more notifications`.
