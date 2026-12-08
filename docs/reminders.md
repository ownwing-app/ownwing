# Reminders

Reminders is your own iCloud Reminders or Google Tasks: on the web at `reminders.<your domain>`, in
the OwnWing app on the iPhone and Android, and in the phones' own Reminders and task apps, kept in
sync. It runs on the same server as [Calendar](calendar.md), so one account on a phone carries both.

## What it does

- **Lists** with their own colour and icon, and the smart lists: Today, Scheduled, Flagged,
  Completed and All.
- **A reminder**: a title, notes, a due date and time, a repeat, a priority, a flag, subtasks, and a
  link to an event or a file.
- Today's reminders also show in Calendar's day view.

## With the people at home

- **Share a list** with someone, or with the whole family (groceries, chores, the holiday packing).
- **Assign a reminder** to someone in your home: it shows in their Today.

## On your devices

| Device | How |
|---|---|
| iPhone | The OwnWing app's Reminders module, and the iPhone's own Reminders through the same one-tap profile as Calendar ([iphone.md](iphone.md)) |
| Android | The OwnWing app's Reminders module, and OpenTasks (free, on F-Droid) and the apps that read its task provider, through the account the app adds ([android.md](android.md)) |
| Mac | The Mac's own Reminders, through the profile from App passwords › Set up this Mac on the web ([computers.md](computers.md)) |
| Anything else | CalDAV with an app password: Thunderbird, DAVx5 with a tasks app ([sync-clients.md](sync-clients.md)) |

## Where it lives

A list is a collection beside your calendars, and each reminder a plain `.ics` file in it:
`<people's files>/<username>/Calendar/<list>/` (the family's under `_family/Calendar/`). Backing
up the people's files folder backs them up ([backup.md](backup.md)).
