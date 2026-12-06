# 0006 · Multi-user OwnWing: private accounts for the family

Date: 2026-11-30 · Status: accepted (owner's decision) · Amends: 0003, memory `home-id`

Until today OwnWing (then HomeLab) had one person. OwnWing ID minted every token with `sub: "owner"`, and
Luma and the two apps that are extensions since refused any other subject. None of them recorded who was signed in.
The owner asked for private accounts for the family. The owner is admin and chooses, for each
person, which apps they get and with what role. Each person sees only their own photos and data,
and their iPhone backs up into their own library.
Design and phases: `tools/agent/design/multi-user.md`.

## Decisions

- **One partition per person, enforced where the data is stored.** Isolation doesn't rely on a
  filter that some handler might forget.
  - Luma runs one library process per person, behind a gateway in the same binary.
  - An app on Postgres keeps one database per person.
  - An app with no personal data except a saved layout uses scopes rather than partitions.
  - An extension's own part of this lives in its `.agents/` (`tools/agent/extensions.md`).
- **The owner's data is the owner's partition, in place.** The owner keeps `sub: "owner"`
  forever. No catalogue, database or token data is rewritten. Other people get `u_<10 base32>`
  ids, which are never reused.
- **OwnWing ID owns identity and access; the apps enforce it.**
  - Home tokens carry `name`, `usr`, `kind` and `scope`. The scope covers only the one app
    the token is for.
  - A person without access to an app never gets a token for it.
  - Roles are named bundles of one app's scopes. There are presets, and admins can create custom
    roles.
  - Only admin accounts can be given an app's admin-only scopes (a terminal, a remote screen).
- **Account kinds:** admin (more than one allowed; the last admin can't be removed), member,
  child (restricted; an admin does recovery) and guest (no private space; only what's shared with
  them).
- **Admins manage accounts, not other people's data.** No app shows an admin another person's
  library or data. The server's root user can still read every file on disk. This is a family
  server, not a zero-knowledge one.
- **Revocation is pushed, with a fallback.**
  - Suspending, removing, resetting or changing someone's roles makes OwnWing ID send each app a
    signed `revoke` event token. The app drops that person's sessions.
  - App sessions also re-check with OwnWing ID every 24 h.
- **Sign-in:**
  - OwnWing ID's Face ID or Touch ID passkeys are usernameless.
  - The passcode is per person and asks for a username. The page shows no names (owner's choice).
  - New people join with a single-use invite link (72 h, with a QR code).
  - `home-id reset <username>`, run by the owner, is the break-glass recovery.
- **Storage** (owner's choice): a new `Users` share, `<users>/<username>/`, holding:
  - `Photos/`: the Luma library, whose `Camera Uploads/` is the phone-backup inbox;
  - one folder per app that keeps documents of its own;
  - `Files/`, for the native Files module.

  The owner's photos and app documents move there too: a reflink or plain copy, checked
  against the stored hashes, then a config switch. The old folders stay for 14 days.
  - App internals (catalogues, thumbnails, Postgres) stay on the SSD.
  - Family members get no NAS or SMB accounts: every access goes through the apps.
- **Files:** a native Files module (web + iPhone) comes in a later phase, under its own ADR.
  Nextcloud stays as it is meanwhile.
- **Backups:** family members' app backups stay on the server. Only the owner's also go to
  the off-site rclone remote.

## Consequences

- Each app's sign-in check changes once, and the deploy order matters: apps go before OwnWing ID
  whenever the claims change. A token without `scope` is accepted only for `owner`; phase 7
  removes that.
- Several Luma processes run instead of one. Several app databases are migrated and backed up
  instead of one.
- Sharing between people (shared albums, a family space) crosses partitions on purpose, through
  explicit share records. It is not a shared table.
