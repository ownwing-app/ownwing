# Contributing to OwnWing

Thanks for wanting to help. OwnWing, your agentic private cloud, is one repository: OwnWing ID (the
sign-in), Photos, Files, Notes, Calendar, Reminders and Contacts, the MCP gateway coding agents
connect to, native iPhone and Android apps, the Mac and Windows sync apps, the installer, and
extensions. It is free and open source (MIT). This page says how to work on it so that a change
lands cleanly.

Security problems don't go in issues or pull requests: see [SECURITY.md](SECURITY.md). Everyone
here follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Find your way

- [`README.md`](README.md) and [`docs/`](docs/) are for people running OwnWing.
- Each app has its own guide: `apps/<app>/AGENTS.md` (and a `README.md` for OwnWing ID, Photos and
  Files), `extensions/<id>/README.md`; the clients are in `clients/` (iPhone, Android, Mac and
  Windows, the installer), the shared contracts, SDKs and crates in `packages/`.
- [`AGENTS.md`](AGENTS.md) is the way in: its task table points each kind of job at the few files it
  needs, and [`tools/agent/`](tools/agent/) is the map of the code (start at `tools/agent/MAP.md`).
  It's written for coding agents, and it's the fastest way in for people too. Architecture
  decisions are in `tools/agent/decisions/`.

Each app is large; you don't need to read the whole repository to change one thing.

## The rules that keep the project whole

- **One sign-in.** Every web app, extension and native app (iPhone, Android, Mac, Windows) signs in
  with OwnWing ID (OpenID Connect, code + PKCE). No app keeps passwords or tokens of its own; sensitive actions use OwnWing
  ID's step-up (`packages/contracts/auth/README.md`).
- **The web and the native apps stay in sync.** The web apps are first-class; the iPhone app is
  fully native SwiftUI and the Android app fully native Compose (no web views). A feature change
  on one side updates [`tools/agent/parity.md`](tools/agent/parity.md) in the same pull request, and
  either ships on the other sides too or gets a dated "iOS later" / "Android later" / "web later"
  row there.
- **One contract per server.** The phone apps talk to the same servers as the web apps. Response
  shapes live in `packages/contracts/<app>/` and the Swift tests decode them: change a response, change its
  fixture and the Swift model in the same pull request (`tools/agent/trees/contracts.md`).
- **The same service layer.** An endpoint for a phone app calls the same domain functions as the
  web UI, so validation, permissions and the audit trail stay identical.
- **Core never depends on an extension.** `apps/`, `clients/` and `packages/contracts/` don't name an extension;
  extensions plug in through their manifest (`docs/extensions.md`).
- **Nothing about one machine in code.** Apps read their settings from the environment; defaults
  are generic (`localhost`, `./data`, `example.com`). Fixtures and tests use made-up people and
  data (Alice, `example.com`), never real ones.

## Secrets never enter git

`.env*` (except `.env.example`), `secrets/`, `.data/`, `prefs/`, `data/`, `users/`, `backups/` and
`local/` are ignored on purpose. Don't commit passwords, keys, tokens, certificates, real
addresses or personal data, not even in a test or a screenshot. Test keys must be visibly fake and
labelled as such. If you commit a secret by mistake, treat it as leaked: rotate it, then tell the
maintainers.

## Run the checks

Every check runs locally, in Docker, before you open a pull request:

```bash
tools/scripts/agent/checks.sh                    # everything, in parallel (a few minutes)
tools/scripts/agent/checks.sh photos files       # only what you touched
```

`tools/scripts/agent/checks.sh --list` prints the areas (each extension in `extensions/` adds its own); logs land in
`~/.cache/ownwing-agent/checks/` (`tools/agent/runbooks/checks.md` lists what each one runs). Also run
`python3 tools/scripts/agent/docs-paths.py` when you change the agent docs, and
`clients/ios/scripts/extensions.sh --check` when you change an extension's manifest or iPhone package;
`tools/scripts/i18n/i18n check` after any user-visible string (OwnWing speaks 53 languages).

You need Docker; the web checks need Node (the scripts load it with `fnm` when it's there). iPhone
screens are built and checked on a Mac with Xcode: run the app in the simulator, in light and dark
mode, before you send the change (`docs/iphone.md`). The Android app builds in Docker
(`tools/scripts/agent/android.sh assembleDebug testDebugUnitTest`; `docs/android.md`). GitHub Actions runs the same checks after you
push.

## Commits and pull requests

- One logical change per commit. A commit leaves every check passing.
- The subject is one plain sentence about what changed, with the area first when it helps:
  `Photos: albums keep their order after a rename`, `OwnWing ID: step-up tokens expire after 60 s`.
  No `feat:`/`fix:` prefixes, no trailing period needed.
- The body, when there is one, says why, and anything a reviewer can't see in the diff.
- A pull request says what it changes, how you checked it (the checks, screenshots of UI on the
  web and the phone apps), and updates `tools/agent/parity.md`, contracts and docs in the same pull request.
- Don't rewrite history that's already pushed to a shared branch.

## Licence

OwnWing is licensed under the [MIT License](LICENSE). By contributing, you agree that your
contribution is licensed under the MIT License, the same terms as the project.
