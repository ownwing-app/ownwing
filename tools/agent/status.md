# Status

The product's state. An install's own state (what's deployed where, its open items) lives in its
`local/` (git-ignored), see `local/AGENTS.md` if present.

## Now (2026-12-04)

- **The product:** OwnWing, your agentic private cloud, MIT. `./ownwing init && ./ownwing up` runs
  Caddy, OwnWing, the MCP gateway and, by profile, Photos, Files, Notes, Calendar, Reminders and
  Contacts; extensions (built by coding agents, screens as adaptive UI) join with `./ownwing ext add`.
  Multi-user (ADR 0006), one language per person (`trees/stack.md`).
- **Sign-in:** OwnWing's OpenID Connect is the only one, on the web (code + PKCE) and the phones
  (native flow, rotating refresh token, token exchange); sensitive actions take a step-up.
- **Clients:** iPhone app (in App Store review; also built on a Mac with
  `clients/ios/scripts/install-on-iphone.sh`), Android (Kotlin, Material 3 Expressive), and the web apps, which are
  what a computer uses (decision 0021, 2026-12-08); Files mounts on a computer over WebDAV
  (`docs/computers.md`). Not built yet: F-Droid, the in-app updaters.
- **Launch prep:** Product Hunt on Monday 2026-12-07; Discord https://discord.gg/jek3qUzUzv. The
  public repo is published from this private one; from 0.2.1 each release is a new commit and tag on top
  of the public history (`local/release/publish.sh --append --tag vX.Y.Z`, the owner's process;
  `runbooks/release.md`); private stays the dev home.
- **Checks:** run locally first (`tools/scripts/agent/checks.sh`); GitHub Actions runs after each push.
  iPhone builds go through a Mac (`tools/scripts/agent/mac.sh`). Memory `local-checks`, `ios-builds`.
- **Open source:** MIT (`LICENSE`, since 2026-12-04; AGPL-3.0 before), user docs in `docs/`, community files at the root. The
  public repo goes out at launch (see above).

## Open items

- **The launch** (`design/workspace.md`, accepted 2026-12-03, ADR 0011): Calendar, Reminders,
  Contacts and Notes as core apps, every Files phase, Photos' family features, app passwords, one
  search, a native Android app, the App Store and GitHub releases, then
  Product Hunt; MCP for coding agents (`design/mcp.md`). **Workstreams A–K built and merged
  2026-12-03**, every check area green, the iPhone app builds; marks, the launch film
  (`docs/launch/film/`) and every string in 50 languages done. Left: run the Android app, the new
  iPhone screens on real devices; the owner's steps (GitHub signing secrets
  in `docs/releasing.md`, the Apple App Group and Keychain Sharing for the iPhone's extensions,
  F-Droid submission, the fresh public history, Product Hunt); TestFlight's public link and the
  App Store are set aside past the launch (owner, 2026-12-04): Apple's reviewer needs a reachable
  demo server and account, which doesn't exist yet (build 1.0.0 (100000000) sits "Ready to Submit"; the next upload is 0.1.1 (100100), the launch version);
  until then the iPhone app is built with Xcode (`docs/iphone.md`). The
  "later" rows in `parity.md`.
- A `prefs` change (light or dark) shows on an app's next page load, not on an open page.
- Not yet tried end to end: a family member's account across the apps.
- OwnWing, not yet: App Attest at step-up key registration; per-session sign-out in the apps
  (`design/sso.md` § Not yet).
- Multi-user, not built: shared albums and the `_family` space, per-person storage and quotas,
  removing an account for good, account switching on a shared phone (`design/multi-user.md` § Not
  built yet).
- Files phase 2 (sharing, family space, links, Locations), then P3–P5 (`design/drive.md` § Phases).
- The stack's known gaps (`trees/stack.md` § Known gaps): addresses after a port change, the
  outpost on a non-443 port, Photos' models, an extension's extra routes in Caddy.
- An extension's own open items are in its `AGENTS.md` and `.agents/parity.md` (`tools/agent/extensions.md`).
- Parity "iOS later" rows (`parity.md`): OwnWing's two-step setup, Groups and Apps screens; Files' whole-folder
  uploads, date and starred filters, multi-select.
- Off-site backups (an extension may keep its own off-site copy).

## History

Newest first; git log has the detail.

- **2026-12-24** · A colour never sits on itself: on every system an app's frame is its pale colour and its logo keeps the full one; listings, posts and launch pictures stand on the plain ground around it.
- **2026-12-24** · The feature film (`docs/launch/feature-film/`): the main film, 55 seconds, no voice: a product reveal on white with the real screens. Not on YouTube or the site yet.
- **2026-12-24** · Community apps in the new brand: the repository's page and words, its index's page, every listed app at its rebranded commit, and ownwing.app/apps on the pale sky with each app's feature graphic on its card.
- **2026-12-24** · 0.3.0, prepared: the rebrand (a house of your own, the flock, every app a room in its colour, Home's app
  library) on every client, and a new introduction film (`docs/launch/film/`, 1:30). Left for the owner: the tag, the npm
  installer, and the film on YouTube (then `INTRO` in `docs/site/src/lib/site.ts` and the link in `README.md`).
- **2026-12-08** · 0.2.1: OwnWing's clients are the web apps, the iPhone app and the Android app (decision 0021); the
  Mac app and the Windows sync app are gone, a computer uses the web and mounts Files over WebDAV (`docs/computers.md`).
- **2026-12-06** · Pomodoro (`extensions/pomodoro`, a focus timer with tasks, stats, an idle screen, the
  accessory and a live activity) is the example extension and the template `./ownwing ext new` copies.
- **2026-12-03** · The core is OwnWing, Photos and Files; every other app is an extension
  (two former core apps left as extensions). New generic manifest fields: `storage.managed` (Files
  shows the app folder read-only; `OWNWING_APP_FOLDERS`) and `backup` (`./ownwing backup` dumps the
  extension's database). The iPhone's generated extension files are per checkout, git-ignored.
- **2026-12-02** · Extensions carry their own agent material (`AGENTS.md`, `.agents/` with skills,
  parity, design, decisions, memory); the core's docs and skills name no extension but the example.
- **2026-12-01** · Open-source readiness: AGPL-3.0, README and `docs/`, SECURITY, CONTRIBUTING,
  code of conduct; `tools/agent/` describes the product, each install's notes move to its `local/`.
- **2026-12-01** · OwnWing: the stack (`compose.yaml`, `Caddyfile`, `./ownwing`),
  extensions with manifests and `packages/sdk/`, an example extension; the configuration contract (no machine
  in code).
- **2026-12-01** · Code layout follows the plain names: `apps/photos`, `apps/files`,
  `packages/contracts/{photos,files}`; a former core app became an extension
  in `extensions/`; Swift `PhotosCore`/`FilesCore`… and generic extension
  modules (`OwnWingModule`). Runtime and wire names unchanged.
- **2026-12-01** · SSO only: every app signs in with OpenID Connect code + PKCE and signs out
  through `/oauth/logout`; the phone on the native flow; OwnWing mints only scoped tokens and no
  app keeps a password of its own. iPhone sign-in: Face ID waits for a tap.
- **2026-11-30** · OwnWing 3 (ADR 0008): authentik-style flows and stages, TOTP, groups, an
  applications registry, step-up tokens; security tightening in every app.
- **2026-11-30** · Files on the iPhone: FilesCore + FilesFeature, folder downloads on both.
- **2026-11-30** · One settings structure: light or dark is the suite's (OwnWing `/api/prefs`),
  one Sign out, one avatar menu in every app, web and iPhone.
- **2026-11-30** · Files' My Drive became the whole `<users>/<name>/` (an app's own folder read-only,
  Photos' usable).
- **2026-11-30** · Files phase 1 (web, ADR 0007).
- **2026-11-30** · Photos' Free up space on the iPhone, deleting only what the server confirms it holds.
- **2026-11-30** · No passcode in any file: OwnWing's first owner comes from a one-time setup
  link; actions unlocks are OwnWing re-confirmations.
- **2026-11-30** · Multi-user (ADR 0006): people, roles and invites in OwnWing; a Photos
  library and an app database per person; Photos phone backup.
- **2026-11-29** · iPhone rounds: Photos viewer, swipes, Places and editor fixes; hub redesign;
  one icon family; Face ID-only lock.
- **2026-11-29** · Photos (and an app that is an extension since) rebuilt natively on iOS 26 with
  every web feature.
- **2026-11-29** · OwnWing (then OwnWing) became the only sign-in for every app.
- **2026-11-29** · The first app ported to Rust + Vite (ADR 0002 step 1; an extension since).
- **2026-11-29** · The monorepo (Photos and two apps that are extensions since, with history), the
  iPhone app v0.1.
