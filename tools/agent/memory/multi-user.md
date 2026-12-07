---
name: multi-user
description: OwnWing is multi-user (ADR 0006, 2026-11-30): the owner keeps sub "owner", one partition per person (a Photos process, an app's database), <users>/<name>/, admin/member/child/guest
metadata:
  type: project
---

Multi-user was approved on 2026-11-30 (ADR 0006, `tools/agent/design/multi-user.md`). The owner (the
first account) is admin. Family members get private accounts with chosen apps and roles.

**Why:** each person should see only their own photos and data, like iCloud or Google Workspace,
and back up their iPhone into their own Photos library.

**How to apply:**
- The owner's `sub` stays `"owner"` forever. The owner's data is their partition, left in place.
  Never rewrite it to a new id.
- Isolation sits at the storage boundary: one Photos library process per person behind a gateway,
  one Postgres database per person for an app that keeps one. An app with no personal data uses
  scopes only.
- People's folders are `<users>/<username>/` (`OWNWING_USERS`) with `Photos` (Photos) and
  an app folder per extension that keeps documents (`storage.perPerson`); the rest of the folder is their Files My Drive.
- Account kinds: admin (several allowed, never the last one removed), member, child, guest. An
  extension's `auth.adminOnly` scopes go only to admins.
- The passcode sign-in asks for a username. The page never lists names.
- Admins manage accounts, never other people's data.
- Files: the Files app (ADR 0007, [[files]]).
- Family members' app backups stay on the server; an extension decides its own off-site copy.

Related: [[ownwing-id]], [[photos-app]].
