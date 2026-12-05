# Notes

Notes is your own Apple Notes or Google Keep: on the web at `notes.<your domain>` and in the OwnWing
app on the iPhone and Android, where it works offline.

## What it does

- **Folders** (folders inside folders), pinned notes, Recent, a trash that keeps notes for 30 days;
  a list or a gallery.
- **Rich text**: headings, bold, italics, underline, strikethrough, colours, lists, checklists you
  tick with a tap, tables, quotes, code, links, dividers; images, files and drawings dropped,
  pasted or picked from Photos and Files.
- **Tags**: write `#word` anywhere in a note. Search finds words in every note, and in the text of
  its images.
- **Versions**: every note keeps its history; open an earlier version and restore it.

## With the people at home

Share a note or a folder with someone, or with the family, to read or to edit. People editing the
same note at once see each other's changes and cursors as they type.

## Locked notes

A locked note asks you to confirm it's you (OwnWing ID's step-up: Face ID, Touch ID, Windows Hello or a fingerprint on the
devices) each time you open it. It keeps a shared screen or a borrowed phone out of it. It is **not
encryption**: the note is stored like the others, and whoever runs the server can read its disk.

## On the phones

- Read and write without a connection; changes sync when the phone reaches your server again, and
  edits made in two places merge.
- **Scan documents** into a note with the camera.
- **Add to Notes** from any app's share sheet; a quick note from the OwnWing app's home.

## Moving in

More on [bringing your data](bring-your-data.md) from other services.

- **Google Keep**: Google Takeout › Keep, then Notes › Import the `.zip`.
- **Notion**: Notion has no importer of its own here: export your workspace or a page as Markdown
  and CSV, then use the Markdown import below on the `.zip`. Its folders become folders and each
  page's text becomes a note. Only text comes across (images and attached files in the export are
  not imported), and Notion's long id suffix stays in its folder names.
- **Evernote**: export a notebook as `.enex`, then Notes › Import.
- **Markdown**: import one `.md` file, or a `.zip` of folders of `.md`, `.markdown` or `.txt` files;
  each becomes a note, its subfolders folders. A file with no heading gets its file name as title.
- **Export** a note or a folder as Markdown or PDF.

## Where it lives

Notes keeps your notes in its own database (one per person, under the install's data folder), with
their attachments beside it, because a rich note isn't a plain file. `./ownwing backup` saves it
with the other apps' data, and a person's export includes their notes ([backup.md](backup.md)).
