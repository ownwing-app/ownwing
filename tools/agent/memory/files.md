---
name: files
description: Files is the drive in apps/files (ADR 0007): My Drive is the whole <users>/<username>/ folder (an extension's managed app folder read-only), one process with a scoped Space per person, web first then iPhone
metadata:
  type: project
---

The owner asked on 2026-11-30 for a Google Drive / iCloud Drive alternative in the suite's
design system, on each person's folder, web first and the iPhone module only after the
web is verified, with full AI features as in Photos. Approved and phase 1 built the same day: one
process with a scoped `Space` per person (not a process per person like Photos), extra folders on
the server as owner-only Locations in phase 2, AI on `photos-ml` plus a small local language model
(phase 4).

**Why:** the goal of OwnWing is a full Google Workspace and iCloud alternative with fast, reliable
apps; sharing between family members is core to a drive, which per-process isolation makes awkward.
**How to apply:**
- Files stay plain files. My Drive is the whole `<users>/<username>/` folder (no `Files/` level):
  Documents, Photos (Photos' library), an extension's app folder (its manifest's `storage.perPerson`), anything else; trash and uploads live in its
  `.files/`, never listed (top-level `.`/`#`/`@` names are hidden: a NAS's `#recycle`, `@eaDir`).
- Every file access goes through `Space` (`openat2` RESOLVE_BENEATH); no shared files table.
- An extension's app folder is read-only in Files when its manifest says `storage.managed` (its
  database names its files by path; `OWNWING_APP_FOLDERS` marks it `:ro`); `Photos/` is usable
  (Photos follows outside changes), but every app folder keeps its name and place. Hand-offs go
  through inboxes.
- Phases in `tools/agent/design/drive.md`. The iPhone module (FilesCore / FilesFeature) exists since
  2026-11-30 (`tools/agent/trees/ios.md` § Files); a change to the API updates its Swift model and test
  with the fixture.
- Sign-in is OwnWing ID only: OpenID Connect code + PKCE on the web (`/auth/login`,
  `/auth/callback`), `POST /api/auth/phone` for the phone's OwnWing token. Files has no passwords or
  passcodes of its own.
- Test on `apps/files/scripts/dev-server.sh` throwaway folders only, never real people's folders.
Related: [[multi-user]], [[photos-app]], [[ownwing-design-language]].
