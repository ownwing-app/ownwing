# OwnWing's names (the rename of 2026-12-02)

Every old product name goes: Luma → Photos, Arca → Files, Home ID / HomeLab ID →
OwnWing ID, the "Home" iPhone app → OwnWing, NeverRent → OwnWing (an
extension's own old names are in its `.agents/design/names.md`). Code, wire, data and install names all take the new ones; nothing keeps an old name for
compatibility (the owner's install is migrated once, by `local/install/rename-cutover.sh`). This
table is the spec every change follows; when a name isn't here, derive it the same way.

## Addresses

| Old | New |
|---|---|
| `auth.<domain>` | `id.<domain>` (the issuer and the passkeys' site: passkeys are added again) |
| `luma.`, `arca.<domain>` | `photos.`, `files.<domain>` |
| outpost path `/.homelab-auth/` | `/.ownwing-auth/` |
| iPhone sign-in callback `homelab://auth/callback` | `ownwing://auth/callback` |

## Sign-in

| Old | New |
|---|---|
| client ids `luma`, `arca` (and roles `luma.*`, …) | `photos`, `files` (`photos.*`, …); OwnWing ID keeps no "legacy" ids |
| `home-ios` (the iPhone's client), reserved `home-id` | `ownwing-ios`, `ownwing-id` |
| "Home token" (OwnWing ID's token an app trades), `home_token`, `homeToken` | "OwnWing token", `ownwing_token`, `ownwingToken` |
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
| OwnWing ID | keys `hid-*`, `hid.*`; `home_id.rs`, `home-id.ts` (and other `home_id`/`homeId` code names) | `ow-*`, `ow.*`; `ownwing_id.rs`, `ownwing-id.ts` (`ownwing_id`, `ownwingId`) |

## The iPhone app

| Old | New |
|---|---|
| Xcode project/target/scheme `Home`, `HomeUITests`, folder `clients/ios/Home` | `OwnWing`, `OwnWingUITests`, `clients/ios/OwnWing` (planned) |
| packages `HomeCore`, `HomeUI` (and the `HomeCore` package folder) | `OwnWingCore`, `OwnWingUI` |
| types `HomeID*`, `HomeStepUp`, `HomeMark`, … | `OwnWingID*`, `OwnWingStepUp`, `OwnWingMark`, … |
| bundle id `<prefix>.home` | `<prefix>.ownwing` (a new app on the phone: the old one is deleted by hand) |
| `ModuleID` raw values `luma`, `arca`; keys `home.*`, `neverrent.apps` | `photos`, `files`; `ownwing.*`, `ownwing.apps` |

## Not renamed

Words that are not product names (a person's `Photos` folder), the
domain `home.arpa` (the LAN's), and history: `tools/agent/decisions/` keeps what was decided under the
names of the day, and git history stays as it is.
