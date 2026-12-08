# Contacts

Contacts is your own address book: on the web at `contacts.<your domain>`, in the OwnWing app on the
iPhone and Android, and in the phones' own Contacts, kept in sync, so calls and messages show
names.

## What it does

- **Cards with every field** the iPhone and Android write: name parts, nickname, photo, company and
  title, phones, emails, addresses, birthday and other dates, relations, websites, notes, your own
  labels. What the phones add to a card is kept when you edit it on the web.
- **Groups** (labels) and **favourites**, which travel in the card itself; search as you type, jump
  by letter, sort by first or last name (Settings).
- **Find and merge duplicates**: Contacts lists people that share a name, an email or a phone
  number; pick the card to keep and merge.
- **Import** vCard (`.vcf`), Google Contacts' CSV and Outlook's CSV into a book; **export** one card,
  a book or everything as vCard or CSV.
- **Address books**: your own, **the family address book** (every member edits, guests only read)
  and books others share with you. Share a book with a person or the whole family, as a viewer or
  an editor, like a calendar.
- **Linked to Photos**: on a contact, pick the person Photos recognised. Their face becomes the
  contact's photo, and a Photos person with no name gets the contact's.
- **Birthdays** you add show in Calendar's Birthdays calendar.

## Moving in

More on [bringing your data](bring-your-data.md) from other services.

- **From Google**: contacts.google.com › Export › Google CSV (or vCard), then Contacts › Import.
- **From iCloud**: icloud.com/contacts › select all › Export vCard, then Contacts › Import.
- **From a phone**: once the phone syncs with OwnWing, move its local contacts into the OwnWing
  account (on an iPhone: Settings › Contacts › Default Account › OwnWing for new ones; export the
  old ones from iCloud as above).

## On your devices

Contacts speaks CardDAV: the phones' own Contacts sign in with an app password (OwnWing › Sign-in
& security › App passwords), the server `contacts.<your domain>` and your username.

| Device | How |
|---|---|
| iPhone | The OwnWing app's Contacts module, and the iPhone's own Contacts through the one-tap profile ([iphone.md](iphone.md)) |
| Android | The OwnWing app's Contacts module, and Android's own contacts through the account the app adds ([android.md](android.md)) |
| Mac | The Mac's own Contacts, through the profile from App passwords › Set up this Mac on the web ([computers.md](computers.md)) |
| Anything else | CardDAV with an app password: Thunderbird, GNOME, KDE, DAVx5 ([sync-clients.md](sync-clients.md)) |

## Where it lives

Each card is a plain `.vcf` file: `<people's files>/<username>/Contacts/<address book>/`, the
family's under `_family/Contacts/`. Any other app that reads vCards can read them, and backing up
the people's files folder backs them up ([backup.md](backup.md)).

## Running it

`COMPOSE_PROFILES` in `.env` includes `contacts` by default (`./ownwing init` asks); `CONTACTS_DATA`
and `CONTACTS_MEMORY` are in [configuration.md](configuration.md). `./ownwing backup` includes
Contacts' databases; the books themselves are in the people's files (`OWNWING_USERS`).
