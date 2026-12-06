# `packages/crates/dav`: OwnWing's DAV layer (crate `ownwing-dav`, lib `dav`)

One Rust library for every OwnWing server that speaks the DAV family (`tools/agent/design/workspace.md`
§ 3.3): Calendar and Reminders (CalDAV, `apps/calendar`), Contacts (CardDAV) and Files' WebDAV
(`webdav`, below). Framework-free and blocking: the app hands it a method, path,
headers and body (off its async threads) and sends back the `http::Response` it gets.

```rust
use dav::{Dav, Flavor, Cached, AppPasswords, authenticate, well_known};
let auth = Cached::new(AppPasswords::new("http://id:3000/internal/app-passwords/verify", "calendar", stack::ServiceKey::load("id")), Duration::from_secs(60));
let dav = Dav::new(my_store, "/dav", Flavor::CalDav);          // Flavor::CardDav for address books
if let Some(r) = well_known(path, "/dav") { return r }          // /.well-known/caldav|carddav → /dav/
let res = match authenticate(&auth, &headers, "OwnWing Calendar") { Ok(p) => dav.handle(&p, method, path, &headers, &body), Err(r) => r };
```

## What it does

- **Discovery:** `/.well-known/caldav` and `/carddav` → `<prefix>/`; `current-user-principal`
  `<prefix>/principals/<username>/`, `calendar-home-set` / `addressbook-home-set`
  `<prefix>/{calendars|addressbooks}/<username>/`. Only your own principal and home answer (403
  otherwise): what others share appears inside your home, as the store decides.
- **PROPFIND** (Depth 0/1; `allprop`, `prop`): `resourcetype`, `displayname`, `getetag`,
  `getcontenttype`, `getctag`, `sync-token`, `supported-calendar-component-set`,
  `current-user-privilege-set`, `supported-report-set`, Apple's `calendar-color` and
  `calendar-order`, descriptions; anything else asked is a 404 propstat (foreign namespaces declared inline).
- **REPORT:** `calendar-multiget` / `addressbook-multiget`, `calendar-query` / `addressbook-query`
  (component and `time-range`, passed to the store's `query`), `sync-collection` (RFC 6578, tokens
  `urn:ownwing:sync:<n>`, deleted members as 404 responses, an unknown token: 403 `valid-sync-token`).
- **Writes:** `PUT` with `If-Match` / `If-None-Match: *` (412), `DELETE` (objects and
  collections), `MKCALENDAR` and extended `MKCOL`, `PROPPATCH` (atomic: 403 + 424 when one property
  can't be kept), `MOVE` between collections. A read-only app password (`<app>:read`) gets 403.
- **Auth:** `Authorization: Basic` with an OwnWing ID app password, checked by `AppPasswords`
  (`POST <id>/internal/app-passwords/verify {username, password, app}` → `{sub, username, scopes}`,
  401/429, with the key to OwnWing ID's internal routes in `X-OwnWing-Internal-Key`:
  `packages/crates/stack`), successes cached by `Cached` (keyed by the password's SHA-256); `StaticAuth` is the
  test double. XML bodies refuse DTDs.

## WebDAV (`dav::webdav`, Files)

Files' drive is a tree of paths, not collections of objects, so WebDAV has its own small model beside
the `Store`: the app implements `Fs` (`stat`, `list`, `mkcol`, `delete`, `copy`, `rename`,
`set_modified`, `quota`; paths normalised, never `.` or `..`) and mounts `WebDav::new("/dav")`.
`GET`, `HEAD` and `PUT` stay in the app, where file bodies are streamed; it calls `WebDav::path` to read
the URL and `WebDav::check_write` before a `PUT` (read-only passwords, locks). `WebDav::handle` does
`PROPFIND` (depth 0/1, finite depth only: `propfind-finite-depth`), `PROPPATCH` (modified time:
`getlastmodified`, Windows' `Win32LastModifiedTime`; the other `Win32*` times are accepted and dropped),
`MKCOL`, `DELETE`, `COPY`, `MOVE` (`Destination`, `Overwrite`), `LOCK` and `UNLOCK` (Class 2: exclusive
and shared write locks, deep locks on folders, `Timeout: Second-N` clamped to a day, refresh by an
empty `LOCK` with the token in `If`, per person so two devices see each other's locks, in memory),
and `options()` (`DAV: 1, 2`, `MS-Author-Via: DAV`, answered without signing in, on the root too, as
Windows' WebClient asks). Live properties include `quota-*` (Finder) and Windows' `Win32*`. `MemFs`
is the reference drive and the tests' fixture; `tests.rs` and `webdav_tests.rs` hold the requests
Finder, Windows Explorer and rclone send.

`AppPasswords` also sends the client's `address` (`authenticate_from`), and a `Principal` carries the
app password's `name` ("Laptop") for activity notes.

## The store

`Store` is the app's side: its collections for a person (`Collection`: id, name, colour,
components, ctag, sync token, writable), objects (`Meta`, `Object`), `put`/`delete` with a
`Condition`, collection create/update/delete, `changes(since)` for sync, and an optional `query` for
time ranges (the default filters by component only). `MemStore` is a complete one in memory: the
reference for ETags, ctags and tombstones, and a test fixture.

## Checks

`tools/scripts/agent/cargo.sh packages/crates/dav test` (the `dav` area of `tools/scripts/agent/checks.sh`): the
requests the iPhone's Calendar, macOS and Thunderbird send, in `src/tests.rs`.
