# Calendar

Calendar is your own Google or iCloud Calendar: on the web at `calendar.<your domain>`, as a module
in the OwnWing app on the iPhone and Android, and inside the phones' and computers' own calendar
apps, kept in sync. Reminders is its companion app on the same server ([reminders.md](reminders.md)).

## What it does

- Day, week, month, year and list views, a small month in the sidebar, jump to today or any date;
  keyboard shortcuts on the web. The week starts and times read the way your language does.
- As many calendars as you like, each with its colour, shown or hidden in one click.
- Events: all-day and multi-day, repeating (every rule the iPhone and Android write, one occurrence
  changed or deleted), a time zone per event, alerts, a place with a map, notes, attachments from
  Files. Drag to create, move and resize; Undo after every change.
- Search events by title, place and notes.

## With the people at home

- **Share a calendar** with someone in your OwnWing, or with the whole family: they can view it, or
  edit it too.
- **The Family calendar**: one calendar everyone in the family sees and fills.
- **Invitations**: invite people in your home to an event; they accept or decline in OwnWing or in
  their phone's own calendar. It all stays inside your install: no email is sent.
- **Free and busy**: when you plan, see when the others are free, without seeing their events.

## Calendars from elsewhere

- **Birthdays** from Contacts, as their own calendar.
- **Public holidays** for your country.
- **Subscriptions**: paste any `.ics` link (a school, a sports team, a work calendar); the server
  refreshes it. They're read-only. The address must be on the internet: one on your own network
  (a NAS, a router, this server) is refused, so a link can't make the server reach inside your home;
  import such a calendar's `.ics` file instead.
- **Import and export** `.ics` files. A Google Takeout or iCloud export goes in as it is: import
  each calendar's `.ics` file into a new calendar. Google Calendar and Outlook work the same way:
  import the `.ics` export, or subscribe to the calendar's `.ics` link to keep it current.

More on moving in: [Bring your data](bring-your-data.md).

## On your devices

| Device | How |
|---|---|
| iPhone | The OwnWing app's Calendar module, and the iPhone's own Calendar: OwnWing app › Settings › This iPhone › Calendar, Reminders & Contacts installs a profile that adds the account in one tap ([iphone.md](iphone.md)) |
| Android | The OwnWing app's Calendar module, and Android's own calendar through the account the app adds ([android.md](android.md)) |
| Mac | OwnWing on the web › Sign-in & security › App passwords › Set up this Mac: the same profile adds Calendar, Reminders and Contacts to the Mac's own apps ([computers.md](computers.md)) |
| Anything else | Thunderbird, GNOME, KDE, Outlook with a CalDAV add-in, DAVx5: CalDAV with an app password ([sync-clients.md](sync-clients.md)) |

Alerts: in the browser while a Calendar tab is open; on the phones, the phone's own calendar
rings them from the synced events. Nothing goes through a push service: the cloud stays at home.

Away from home, the phones sync whenever they can reach your server: over your home network, or
over a tailnet ([tailnet.md](tailnet.md)).

## Where it lives

Every event is a plain `.ics` file in its calendar's folder, in your own folder of people's files:
`<people's files>/<username>/Calendar/<calendar>/` (the family's under `_family/Calendar/`). Files
shows the Calendar folder read-only, as it does every app's own folder. The server keeps a small
index next to it, which it rebuilds from the files, so backing up the people's files folder backs up
every calendar ([backup.md](backup.md)).
