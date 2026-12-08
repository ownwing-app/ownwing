# OwnWing's names (the renames of 2026-12-02, 2026-12-06 and 2026-12-07)

Every old product name goes: Luma → Photos, Arca → Files, Home ID / HomeLab ID →
OwnWing ID → OwnWing (2026-12-06, decision 0016: the sign-in has no name of its own), the "Home" iPhone app → OwnWing, NeverRent → OwnWing (an
extension's own old names are in its `.agents/design/names.md`). Code, wire, data and install names all take the new ones; nothing keeps an old name for
compatibility (the owner's install is migrated once, by `local/install/rename-cutover.sh`). This
table is the spec every change follows; when a name isn't here, derive it the same way.

## Addresses

| Old | New |
|---|---|
| `auth.<domain>`, then `id.<domain>` | `ownwing.<domain>` (2026-12-06; the issuer and the passkeys' site: passkeys are added again each time) |
| `luma.`, `arca.<domain>` | `photos.`, `files.<domain>` |
| outpost path `/.homelab-auth/` | `/.ownwing-auth/` |
| iPhone sign-in callback `homelab://auth/callback` | `ownwing://auth/callback` |

## Sign-in

| Old | New |
|---|---|
| client ids `luma`, `arca` (and roles `luma.*`, …) | `photos`, `files` (`photos.*`, …); the sign-in keeps no "legacy" ids |
| `home-ios` (the iPhone's client), reserved `home-id` | `ownwing-ios`, `ownwing-id` |
| "Home token" (the sign-in's token an app trades), `home_token`, `homeToken` | "OwnWing token", `ownwing_token`, `ownwingToken` |
| `POST /api/auth/home` (the phone's exchange at each app) | `POST /api/auth/phone` |
| header `X-Home-Step-Up` | `X-OwnWing-Step-Up` |
| cookies `hid_session`, `hid_enroll`, `hid_site`, `hid_site_state`, `hid_state` | `ow_session`, `ow_enroll`, `ow_site`, `ow_site_state`, `ow_state` |

## Configuration

| Old | New |
|---|---|
| `HOME_ID_*` (every app, the SDKs) | `OWNWING_ID_*` (e.g. `OWNWING_ID_ISSUER`, `OWNWING_ID_PUBLIC_KEY`, `OWNWING_ID_TOKEN_URL`, `OWNWING_ID_URL`) |
| `HID_PORT` | `OWNWING_ID_PORT` |
| `LUMA_*`, `ARCA_*` | `PHOTOS_*`, `FILES_*` |
| `HOME_DEV_*` (simulator), `HOME_DEV_LUMA_URL`, … | `OWNWING_DEV_*`, `OWNWING_DEV_PHOTOS_URL`, … |
| a per-app install's own data folders | the stack's own folders under `OWNWING_DATA` (`id/`, `photos/`, `files/`, `extensions/<id>/`) |

## Apps' own names

| App | Old | New |
|---|---|---|
| Photos | cookies/keys `luma-*`, `luma.*`; `.luma-incoming`; iPhone routes `luma/…`, keys `luma.*`, background tasks `<bundle>.luma.backup.*` | `photos-*`, `photos.*`; `.photos-incoming`; `photos/…`; `<bundle>.photos.backup.*` |
| Files | `arca_session`; `arca.db`; `.arca/`, `.arca-tmp` in each person's folder; keys `arca-*`, `arca.*`; routes `arca/…` | `files_session`; `files.db`; `.files/`, `.files-tmp`; `files-*`, `files.*`; `files/…` |
| The sign-in (`apps/auth`) | keys `hid-*`, `hid.*`; `home_id.rs`, `home-id.ts` (and other `home_id`/`homeId` code names) | `ow-*`, `ow.*`; `ownwing_id.rs`, `ownwing-id.ts` (`ownwing_id`, `ownwingId`) |

## The iPhone app

| Old | New |
|---|---|
| Xcode project/target/scheme `Home`, `HomeUITests`, folder `clients/ios/Home` | `OwnWing`, `OwnWingUITests`, `clients/ios/OwnWing` (planned) |
| packages `HomeCore`, `HomeUI` (and the `HomeCore` package folder) | `OwnWingCore`, `OwnWingUI` |
| types `HomeID*`, `HomeStepUp`, `HomeMark`, … | `OwnWingID*`, `OwnWingStepUp`, `OwnWingMark`, … |
| bundle id `<prefix>.home` | `<prefix>.ownwing` (a new app on the phone: the old one is deleted by hand) |
| `ModuleID` raw values `luma`, `arca`; keys `home.*`, `neverrent.apps` | `photos`, `files`; `ownwing.*`, `ownwing.apps` |

## The sign-in (2026-12-06, decision 0016)

| Old | New |
|---|---|
| the product name **OwnWing ID** ("Sign in with OwnWing ID", "your OwnWing ID") | **OwnWing** ("Sign in with OwnWing", "your OwnWing account", "your OwnWing address" for the server field) |
| default host `id.<domain>` (`id.example.com` in examples and tests) | `ownwing.<domain>` (`ownwing.example.com`; `ownwing.ownwing.localhost` on a machine with no domain) |
| the component's code names | unchanged, `id` is its role: service `id`, `OWNWING_HOST_ID`, `OWNWING_ID_*`, `<data>/id/`, `<data>/secrets/id/`, `ownwing-id` (crate, binary, client id, skill), `OwnWingID*` types |

## Community apps (2026-12-07, decision 0015)

| Old | New |
|---|---|
| the product name **the Store**, **the OwnWing Store** ("add it from the Store", "list your app in the Store") | **Community apps** ("add it from Community apps", "list your app in Community apps"); one app in it is "a community app" |
| an app's **Store listing**, its Store presentation | its **listing** (the feature graphic, screenshots, descriptions and what's new) |
| `OWNWING_STORE_URL` | `OWNWING_COMMUNITY_APPS_URL` |
| the index cache `<data>/store/` | `<data>/community-apps/` (the old folder is a cache: delete it) |
| the skill ownwing-store-listing, the scripts in tools/scripts/store-listing/, tools/scripts/agent/test-store.sh | `ownwing-app-listing`, `tools/scripts/app-listing/`, `tools/scripts/agent/test-community-apps.sh` |
| the iPhone's dev route `store/<n>`; Android's `StoreShotsTest`, `build/store/` | `listing/<n>`; `ListingShotsTest`, `build/listing/` |
| `./ownwing` functions `store_*`, `STORE_*`; `ext list`'s source `store` | `community_*`, `COMMUNITY_*`; `community` |
| ownwing.app (docs/site/): scripts/store.mjs, src/data/store.json, src/lib/store.ts, public/store/; the nav's "Store" | `docs/site/scripts/community-apps.mjs`, `docs/site/src/data/community-apps.json`, `docs/site/src/lib/community-apps.ts`, docs/site/public/listings/ (made by the build); "Community apps" |
| the design tools/agent/design/store.md | `tools/agent/design/community-apps.md` |
| kept, outside this repository or on installs | `store.ownwing.app`, `ownwing-app/ownwing-store`, an extension's `store/` folder, `.ownwing-store.json` (`tools/agent/design/community-apps.md` says why) |

## Not renamed

Words that are not product names (a person's `Photos` folder), the
domain `home.arpa` (the LAN's), and history: `tools/agent/decisions/` keeps what was decided under the
names of the day, and git history stays as it is.
