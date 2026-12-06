# Tree: Contacts (`apps/contacts`)

`contacts.<domain>` (client `contacts`). The API is `packages/contracts/contacts/README.md`; the DAV layer is
`packages/crates/dav` (`packages/crates/dav/README.md`, `Flavor::CardDav`); rules in `apps/contacts/AGENTS.md`.

**See it.** Browser: `cd apps/contacts/web && npm run build`, then `apps/contacts/scripts/dev-server.sh`
(127.0.0.1:8100, throwaway folders; `CONTACTS_RESET=1` starts empty), sign in with the cookie
`apps/contacts/scripts/dev-signin.sh [alex|sam]` prints (it trades a DEV-key token at `/api/auth/phone`).
There is no Photos behind it (the Photos link is hidden) and no Calendar. CardDAV needs OwnWing ID's app
passwords: a test stack (`tools/agent/trees/stack.md` § Testing it), or the server tests
(`server/src/tests.rs` `carddav_and_the_api_see_the_same_files`). iPhone: `OWNWING_DEV_CONTACTS_URL` +
`OWNWING_DEV_CONTACTS_TOKEN` (that cookie's value), routes `contacts/…` (`tools/scripts/agent/routes.sh`).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A field on a contact | `server/src/model.rs` (`to_json` reads it, `apply` writes it, `FIELDS` in `api.rs` lets a client send it), `packages/contracts/contacts/README.md` + `contact.json`/`contacts.json`, `web/src/api.ts` + `editor.tsx` + `card.tsx`, `ContactsCore/Models.swift` + `Draft.swift`, the Swift screens, `parity.md` | the `.vcf` is the truth: keep what you don't understand (`vcard.rs` round-trips every line); a property the phones don't know is an `X-OWNWING-*` |
| A new endpoint | `server/src/api.rs` (`router()`, a handler that runs the store in `blocking`), a test in `server/src/tests.rs`, the contract and a fixture, `web/src/api.ts`, `ContactsCore/ContactsAPI.swift` | writes need `X-Contacts: 1` (the `guard` middleware) |
| Who sees a book | `server/src/store.rs` `role` / `colls` (own, `_family`, grants), `davstore.rs` (the DAV home's `<owner>~<slug>` ids) | the same rule for the API and CardDAV: both go through `Store` |
| Labels (mobile, home, Cabin…) | `model.rs` `label_of` (vCard → keyword) and `label_to` (keyword → `TYPE=` or an `X-ABLabel` group), `APPLE` table | Apple's `_$!<Mobile>!$_` and plain `TYPE`s both read; a custom label is the text itself |
| Import or export a format | `server/src/csv.rs` (Google and Outlook columns, `import`/`export`), `vcard.rs` (2.1, 3.0, 4.0 in, 3.0 out), `api.rs` `import` / `export_cards` | the CSV round trip test (`csv::tests::export_reads_back`) |
| Duplicates and merging | `api.rs` `clusters` (name, e-mail, phone) and `merge`; `model.rs` `merge` (fields joined, lists without repeats) | merge needs write on every card; the kept card keeps its UID and file |
| Groups and favourites | `model.rs` (`CATEGORIES`, `X-OWNWING-FAVORITE`), `api.rs` `regroup` and the `/api/groups` handlers | a group is only a label on cards: renaming rewrites every card you can write |
| Linked to Photos | `server/src/photos.rs` (the client), `api.rs` `photos_link` / `photos_people` / `photos_face`; Photos side: `apps/photos/server/src/gateway.rs` `internal`, `api.rs` `face_crop` (`?format=jpeg`) | Photos names an unnamed person with the contact's name at link time (one way): a later rename isn't followed (`parity.md` gap) |
| A contact opens their photos in Photos | web `card.tsx` (`photos.url` + `/people/<id>`; `url` is `CONTACTS_PHOTOS_PUBLIC_URL`, set in `compose.yaml`), iPhone `ContactsFeature/Screens/Detail.swift` (the `openPhotosPerson` environment action, set in `clients/ios/OwnWing/App/RootView.swift`: `app.photos.link = .person(…)`, `app.open(.photos)`) | the card hides the link when Photos isn't configured; Contacts never names Photos' page routes in its server |
| Birthdays for Calendar | `api.rs` `birthdays` (`/internal/birthdays`); Calendar's side `apps/calendar/server/src/contacts.rs` | only with Contacts' internal key (`guard`, `Config::internal_key`, `/run/service/contacts`: Calendar holds it; else 403); Caddy 404s `/internal/` |
| A new MCP tool (agents, through the gateway; `contacts` tokens) | `server/src/mcp_tools.rs` `specs()` (name, description, input and output schema, annotations) and its method in `Tools::run`, calling the same `api.rs` `*_op` functions as the web, `packages/contracts/mcp/contacts.json` (`UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshot` in `apps/contacts/server`, review the diff), `mcp_tests.rs`, the parity row | a write passes `Some(&self.who.actor())` so the card says "Alice, through Claude Code" (`X-OWNWING-CHANGED-BY`, the web's next edit clears it); ids are `<owner>/<book>/<name>`; a read-only tool needs `read: true`; other people's books answer not found unless shared |
| OwnWing ID's service calls (`usage`, `export`, `erase`) | `server/src/service.rs` (`App::service_caller` checks the event token, `aud` contacts), `mcp_tests.rs`, `packages/contracts/contacts/usage.json` | the family's books are never erased or counted as theirs; the export holds copies of the cards they added there (`X-OWNWING-CREATED-BY`, set when a card is made in a family book); no `/api/today` |
| A CardDAV behaviour | `packages/crates/dav/src/lib.rs` (protocol), `apps/contacts/server/src/davstore.rs` (the store), tests in both | `packages/crates/dav` names no app |
| A visible string | web `t("contacts.…")`; server `lang.rs` `t("contacts.err.…")`; iPhone `t("ios.contacts.…")`; then `tools/scripts/i18n/i18n extract` | shared shell strings are `contacts.shell.*` |

Every change: `tools/scripts/agent/checks.sh contacts dav` (server tests, web lint and build), `swift` for the
phone, a `parity.md` row (§ Contacts).

## Files

| Path | What |
|---|---|
| `apps/contacts/server/src/store.rs` | where books live: `<users>/<owner>/Contacts/<slug>/` (`.collection.json` + `<name>.vcf`), the family's owner `_family`; the per-owner index (`<data>/index/<owner>.db`: each card's JSON without its photo, words and digits for search, revisions) that follows the files; `contacts.db` (people, grants, settings); roles |
| `apps/contacts/server/src/vcard.rs`, `model.rs`, `csv.rs` | vCard parse/write (lossless), contact ↔ JSON and merging, Google/Outlook CSV |
| `apps/contacts/server/src/api.rs` | routes, sign-in (the SDK's `SignIn`, as Files), the JSON API, CardDAV at `/dav`, search, `/internal/birthdays` |
| `apps/contacts/server/src/mcp.rs`, `mcp_tools.rs`, `mcp_tests.rs` | the MCP server at the internal `/mcp` (rmcp): sign-in, tools, resources, prompts, subscriptions fed by `Store::changes`; its tests |
| `apps/contacts/server/src/service.rs` | OwnWing ID's service calls about a person: `usage`, `export`, `erase` |
| `apps/contacts/server/src/davstore.rs`, `photos.rs` | `dav::Store` on the same store; the client of Photos' gateway |
| `apps/contacts/server/src/{session,lang,config}.rs` | `contacts_session`, the person's language, the environment |
| `apps/contacts/web/src/` | React app: `ContactsApp.tsx` (list, letters, filters), `card.tsx`, `editor.tsx`, `pages.tsx` (duplicates, import/export, settings), `manage.tsx` (books, sharing, groups), `shell.tsx` (the frame), `api.ts`, `contacts.ts` (sections, search) |
| `apps/contacts/scripts/` | `dev-server.sh`, `dev-signin.sh` |
| `packages/crates/dav/` | the DAV layer (`packages/crates/dav/README.md`) |

iPhone: `clients/ios/Packages/OwnWingCore/Sources/ContactsCore`, `ContactsFeature`; decode tests
`clients/ios/Packages/OwnWingCore/Tests/CoreTests/ContactsContractTests.swift`.
