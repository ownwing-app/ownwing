# 0010 · One name per thing: the old names leave the wire and the data too

Date: 2026-12-02 · Status: accepted (owner's decision, 2026-12-02) · Replaces: the "stored names stay
old" rule of `tools/agent/design/ownwing.md` § Names (2026-12-01)

The apps were renamed for people on 2026-12-01 (Luma → Photos, Arca → Files,
Home ID → OwnWing ID, the Home app → OwnWing), but their wire and stored names kept the old ones so
no session, phone or folder had to move: `LUMA_*` variables, `arca.db`,
`hid_*` cookies, client ids `luma`/`arca`, `X-Home-Step-Up`, `auth.<domain>`. Every agent
had to search both spellings, and code read as "photos, or photos on an older install".

## Decision

Every old name goes, everywhere: code, wire, configuration, data, the install. `tools/agent/design/names.md`
is the table. OwnWing ID keeps one client id per core app and no "legacy" spelling. There is one
install, migrated once by its own script (in the install's private `local/`); everyone signs in
again once, passkeys are added again at `id.<domain>`, and the iPhone app is a new app
(`<prefix>.ownwing`). `docs-paths.py` fails on an old name in a doc; history keeps them
(`tools/agent/decisions/`, git).

## Consequences

- One spelling to search; no compatibility branches in OwnWing ID, the apps or the phone.
- Backups signed under the old label don't verify: fresh backups follow the cutover.
- The rename was mechanical (a rule set over every tracked file, the translation memory moved with
  its strings), then checked by every check area; collisions it caused (a variable that took a
  name already in scope, "luma" as image brightness) were fixed by hand.
