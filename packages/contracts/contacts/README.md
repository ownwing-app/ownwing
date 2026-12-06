# Contacts contract (`apps/contacts/server/src/api.rs`)

One server at `contacts.<domain>` (OIDC client `contacts`, scopes `contacts` and `shared`). Consumers:
the web (`apps/contacts/web/src/api.ts`) and the iPhone module (`clients/ios/Packages/OwnWingCore/Sources/ContactsCore`,
decoded by `clients/ios/Packages/OwnWingCore/Tests/CoreTests/ContactsContractTests.swift`; `tools/agent/parity.md` § Contacts).
The fixtures are printed by the server's tests from made-up data
(`cargo test dump_fixtures -- --ignored --nocapture` in `apps/contacts/server`; `tools/agent/trees/contacts.md`).

## Rules

- Sign-in: OwnWing ID (`packages/contracts/auth`), `aud` = `contacts`, scopes `contacts` (own address books) and
  `shared` (what others share). The web signs in with OpenID Connect at `GET /auth/login?next=`, back at
  `GET /auth/callback`, and keeps the `contacts_session` cookie. The phone trades the app's OwnWing token at
  `POST /api/auth/phone {token}` -> `{token, person}` and sends `Authorization: Bearer <token>`.
  `POST /api/logout`, `GET /auth/logout`, `/auth/account`, `/auth/apps`, `POST /auth/events` work as in Calendar
  (`packages/contracts/calendar/README.md`).
- Every request that changes something sends `X-Contacts: 1` (and, from a browser, the app's own Origin).
- Errors: a status and `{error}` (`error.json`): 401 sign in, 403 not yours to change, 404 not here, 409 changed
  since you read it (the `etag` you sent didn't match), 400 a bad field.
- **Ids.** A book is `"<owner>/<slug>"` (`alex/contacts`; the family's owner is `_family`); a contact is
  `"<owner>/<slug>/<name>"`, `name` being its `.vcf` file's name without the extension. Each part is URL-encoded in paths.
- **Dates** (`birthday`, `dates[].value`): `YYYY-MM-DD`, or `--MM-DD` when the year isn't known.
  `updated` is milliseconds since 1970.
- **Labels.** `label` of a phone, email, address, URL, date or relation is a lowercase keyword
  (phones: `mobile iphone home work main home-fax work-fax pager other`; emails: `home work other`;
  addresses: `home work other`; URLs: `homepage home work other`; dates: `anniversary other`; relations:
  `spouse partner child parent mother father sibling brother sister friend assistant manager other`),
  or the person's own text as written (`Cabin`) for a custom label. Empty = no label.
- Add fields freely; renaming or removing one is breaking (`tools/agent/trees/contracts.md`).

## Shapes

**Contact** (`contacts.json` items): `{id, uid, book, kind, displayName, name:{prefix, given, middle, family, suffix,
nickname, phoneticGiven, phoneticFamily}, company, department, title, phones:[{label,value}],
emails:[{label,value}], addresses:[{label, street, city, region, postalCode, country}], urls:[{label,value}],
social:[{label,value}], birthday, dates:[{label,value}], relations:[{label,name}], notes, groups:[string],
favorite, hasPhoto, photoTag, photosPerson:{id, name}|null, role, readonly, etag, updated}`.
`kind` is `person` or `company`. `displayName` is built by the server (nickname-less: given + family, else company,
else first email or phone), in the person's `displayOrder`. `photoTag` changes with the photo (cache key for
`GET .../photo`). `role`: yours on its book. A write sends any of the editable fields (everything except `id`, `uid`,
`displayName`, `hasPhoto`, `photoTag`, `role`, `readonly`, `etag`, `updated`); fields left out stay as they are, lists
replace the whole list.

**Book** (`books.json`): `{id, owner:{sub, username, name}, slug, name, color, role, readonly, family, grants, ctag,
count}`. `grants`: `[{grantee:{kind:"person"|"family", sub}, role:"viewer"|"editor"}]` (the owner sees them).

**Group** (`groups.json`): `{name, count}`: a group is a label on contacts (vCard `CATEGORIES`), listed from the
contacts you can see.

**Duplicates** (`duplicates.json`): `{groups:[{reason:"name"|"email"|"phone", contacts:[Contact]}]}`.

**Search** (`search.json`): `{app:"contacts", items:[{id, title, subtitle, kind:"contact", url}]}`, the shape every
OwnWing app answers (`url` is a path on the app's own host).

## Endpoints

```
GET    /api/me                          me.json {person, scopes, app:"contacts", theme, locale, dav:{url, username}, settings}
GET    /api/people                      people.json {people:[{sub, username, name}]}
GET    /api/settings · PUT {sortBy?, displayOrder?}   settings.json {sortBy:"given"|"family", displayOrder:"given"|"family"}

GET    /api/books                       books.json {books:[Book]}  yours, the family's, shared with you
POST   /api/books {name, color?, family?}              Book
PATCH  /api/books/{owner}/{slug} {name?, color?}       Book
DELETE /api/books/{owner}/{slug}                       {ok}  (the owner; a shared one: leaves it)
PUT    /api/books/{owner}/{slug}/grants {grants}       Book  (the owner only)
GET    /api/books/{owner}/{slug}/export?format=vcard|csv   a whole book (text/vcard or text/csv, Google's columns)
POST   /api/books/{owner}/{slug}/import?format=auto|vcard|google|outlook   body: the file   import.json {imported, skipped, merged}

GET    /api/contacts?book=&group=&favorites=1&q=   contacts.json {contacts:[Contact]}  everything you can see, sorted by `sortBy`
GET    /api/contacts/{owner}/{slug}/{name}         Contact
POST   /api/contacts {book, …fields}               Contact
PATCH  /api/contacts/{owner}/{slug}/{name} {…fields, etag?, book?}   Contact  (book: moves it)
DELETE /api/contacts/{owner}/{slug}/{name}         {ok}
GET    /api/contacts/{owner}/{slug}/{name}/photo   the image (image/jpeg, png, gif, webp, heic, heif: the type read from the bytes, never the card's), 404 without one; bytes that aren't one of those come as an application/octet-stream download; always sandboxed (CSP `sandbox`, nosniff)
PUT    /api/contacts/{owner}/{slug}/{name}/photo   body: the image (up to 8 MB)   Contact
DELETE /api/contacts/{owner}/{slug}/{name}/photo   Contact
GET    /api/contacts/{owner}/{slug}/{name}/export?format=vcard|csv   one card
GET    /api/contacts/export?format=vcard|csv[&book=]   all you can see (or one book)
POST   /api/contacts/{owner}/{slug}/{name}/photos-link {personId|null, usePhoto?: true}   Contact (links a Photos person; their face becomes the photo, an unnamed Photos person gets the contact's name)

GET    /api/photos/people               photos_people.json {available, url, people:[{id, name, count, face}]}  Photos' people for you (available false: no Photos; `url` is Photos' public address, where `/people/{id}` is a person's page)
GET    /api/photos/faces/{id}           a face crop (image/jpeg) from Photos

GET    /api/groups                      groups.json {groups:[{name, count}]}
POST   /api/groups/rename {from, to}    {ok, changed}
POST   /api/groups/delete {name}        {ok, changed}   (the label leaves its contacts; they stay)
PUT    /api/groups/members {name, add:[id], remove:[id]}   {ok, changed}

GET    /api/duplicates                  duplicates.json
POST   /api/duplicates/merge {ids:[id…], keep?:id}   Contact  (the fields of all, into keep (default: the first); the others are deleted)

GET    /api/search?q&limit              search.json

GET    /api/usage                       usage.json {app, bytes, items}  the .vcf files of their own books (OwnWing ID only: `X-OwnWing-Service` event token, aud contacts)
POST   /api/export                      a ZIP: Contacts/<book>.vcf for each own book, Family copies/<book>.vcf for the cards they added to the family's (204: nothing)
POST   /api/erase                       {app, erased: true}  their books, index, sessions, settings and the grants naming them; never the family's or shared books; the owner never (403)

GET    /internal/birthdays?sub=&username=   birthdays.json {birthdays:[{uid, name, date}]}  (Calendar asks, with the key to Contacts' internal routes in `X-OwnWing-Internal-Key`; without it 403 {error:"forbidden"}; never through Caddy)
```

Favourites and groups live in the card (`X-OWNWING-FAVORITE`, `CATEGORIES`), so they sync and export with it.

## CardDAV (the phones' and computers' own apps)

`/.well-known/carddav` -> `/dav/`; principal `/dav/principals/<username>/`, address-book home
`/dav/addressbooks/<username>/`. HTTP Basic with an OwnWing ID app password (scope `contacts:read` or `contacts:write`),
checked at OwnWing ID's `POST http://id:3000/internal/app-passwords/verify` and cached a minute. The home holds your books,
the family's (`_family~<slug>`) and those shared with you (`<owner>~<slug>`); each object is the same `.vcf` file the API reads
(`packages/crates/dav/README.md`).
