# Bring your data

How to move what you already keep elsewhere into your OwnWing. Each section says only what OwnWing
does today; the app's own page has the details.

## Photos

Photos has no importer of its own: it works on the plain files in each person's `Photos` folder
([install.md](install.md) says where `<users>` lives). To bring a library in:

1. Export it from where it is: Google Photos through [Google Takeout](https://takeout.google.com),
   iCloud through icloud.com › Photos › download originals (or Apple's data and privacy request).
2. Unzip it and put the pictures and videos in the person's `Photos` folder, with Files' upload or
   your own file copy. Photos finds them within seconds and files them by the date in each file.

Photos reads the dates inside the files (EXIF); it does not read Google Takeout's `.json` side files.
Pictures whose own metadata has no date wait in a **No date** group, where you can set one. From the
phones, the OwnWing app backs up the camera roll to your server ([iphone.md](iphone.md),
[android.md](android.md)).

## Files

Drag files or whole folders into Files on the web, upload from the iPhone and Android apps, or copy
them into Files mounted as a drive on your computer ([computers.md](computers.md)). Any WebDAV
client also works, rclone included, with an app password ([sync-clients.md](sync-clients.md)).
Everything lands as plain files in the person's folder.

## Calendar

- **Google Calendar, iCloud, Outlook**: export each calendar as an `.ics` file (a Google Takeout or an
  iCloud export goes in as it is) and import it into a calendar in Calendar.
- To keep a calendar current instead, subscribe to its `.ics` link; the server refreshes it
  (subscriptions are read-only).

More in [calendar.md](calendar.md).

## Contacts

Import vCard (`.vcf`), Google Contacts' CSV or Outlook's CSV into an address book. From Google:
contacts.google.com › Export; from iCloud: icloud.com/contacts › select all › Export vCard. More in
[contacts.md](contacts.md).

## Notes

- **Google Keep**: Google Takeout › Keep, then Notes › Import the `.zip`.
- **Evernote**: export a notebook as `.enex`, then Notes › Import.
- **Notion**: export as Markdown and import the `.zip` with the Markdown importer (text only;
  images and attachments in the export are not imported).
- **Markdown**: one `.md` file, or a `.zip` of folders of `.md`, `.markdown` or `.txt` files; the
  folders become folders.

More in [notes.md](notes.md).
