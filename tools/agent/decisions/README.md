# Decisions (ADRs)

One line per record. Read the record before changing structure, stack or sign-in.

| ADR | Title | Status | Decision |
|---|---|---|---|
| `0001-monorepo.md` | One repository for every app, web and iOS | accepted 2026-11-29 | `home-superapp` holds `apps/`, `clients/ios/`, `packages/contracts/`, `agent/`; each app keeps its toolchain and history. |
| `0002-backend-strategy.md` | One stack: Rust servers + React/Vite web apps | accepted 2026-11-29 | Every app converges on Luma's shape, one app at a time: the first port done (an extension since); the other one is an extension still on Next.js. |
| `0003-native-api-and-auth.md` | How the iPhone talks to each server | accepted 2026-11-29; amended by 0006, 0008 | The phone signs in once to OwnWing ID, then trades a per-module Home token for each module's credential. |
| `0004-ios-architecture.md` | iOS app architecture | accepted 2026-11-29; amended by 0005 | SwiftUI only, iOS 26+, one package with `<M>Core`/`<M>Feature` targets, XcodeGen, no web views. |
| 0005 | (moved to an extension) | accepted 2026-11-29 | A decision about one extension's own screens; it lives in that extension's `.agents/decisions/` under the same number. |
| `0006-multi-user.md` | Multi-user OwnWing: private accounts for the family | accepted 2026-11-30 | One partition per person at the storage boundary; owner keeps `sub "owner"`; OwnWing ID owns roles and scopes. |
| `0007-drive.md` | Arca: OwnWing's own drive | accepted 2026-11-30 | A new Rust + Vite app at files.example.com: one process, a scoped `Space` per person, plain files. |
| `0008-sso-rebuild.md` | OwnWing ID: an authentik-inspired single sign-on | accepted 2026-12-01 | authentik's architecture in one Rust binary: flows, policies, an OIDC provider, step-up; the only sign-in. |
| `0009-extensions-own-their-agent-material.md` | Extensions own their agent material | accepted 2026-12-02 | Each extension keeps its skills, parity, catalogs and checks in `extensions/<folder>/.agents/`; `tools/scripts/agent/sync-agents.sh` attaches them (git-ignored links and index), so the core names no extension. |
| `0010-one-name-per-thing.md` | One name per thing | accepted 2026-12-02 | Every old product name leaves code, wire, data and the install (`tools/agent/design/names.md`); one client id per app, no legacy spelling; the one install is migrated once. |
| `0011-the-launch-workspace.md` | The launch workspace | accepted 2026-12-03 | Calendar, Reminders, Contacts and Notes join the core; one Rust DAV layer; app passwords from OwnWing ID; a native Android app and Mac and Windows sync apps; parity across web, iPhone and Android (`tools/agent/design/workspace.md`). |
| `0012-android-material-expressive.md` | Android looks like Android | accepted 2026-12-04 | The Android app is Material 3 Expressive in OwnWing's colours (tonal schemes from each app's colour, Google Sans Flex, Google's components and motion), same screens and words as the iPhone. |
| `0013-mit-license.md` | OwnWing is MIT-licensed | accepted 2026-12-04 | The repository and every package are under the MIT License (was AGPL-3.0), so people can build on it freely; bundled third-party material keeps its own licence. |
| `0014-repository-layout.md` | Six folders at the top | accepted 2026-12-04 | `apps`, `extensions`, `clients` (ios, android, desktop, installer), `packages` (contracts, sdk, crates), `docs` (site, brand, launch) and `tools` (scripts, i18n, templates, agent): fewer folders on the first page, nested by role. |
| `0015-the-store.md` | The OwnWing Store | accepted 2026-12-04 | Community apps listed in a public, reviewed repository (one `app.yml` with a repo and commit each), installed with `./ownwing ext add <id>`, browsed at ownwing.app/apps. |
| `0016-the-sign-in-is-ownwing.md` | The sign-in is just OwnWing | accepted 2026-12-06 | People read "OwnWing" (no "OwnWing ID"), at `ownwing.<domain>`; the code keeps `id` as the component's name (service, `OWNWING_ID_*`, `<data>/id/`, `ownwing-id`), so no install's data or configuration moves. |
| `0017-adaptive-ui-next.md` | Adaptive UI, next: compiled-code fidelity from data | accepted 2026-12-06 | Evolve version 1 (revisions 4–9, `requires` + server-side lowering); one Rust UI core under native SwiftUI, Compose and WinUI 3 renderers, the web on TypeScript; motion, gestures and drive tables as data; dotLottie; native islands as the escape hatch; fidelity measured by a checklist and a twin suite. |
| `0018-the-mac-app.md` | The Mac app: the iPhone's packages in a native macOS app | accepted 2026-12-06 | A second target (`OwnWingMac`) in `clients/ios` on the same package and app shell, a Mac frame (sidebar, menus, Settings window, menu-bar live item), Finder through the iPhone's File Provider; the Rust-engine Mac sync app is removed (Windows keeps the engine). |
| `0019-notifications.md` | Notifications: one feed, every app posts, every system shows it | accepted 2026-12-06 | OwnWing keeps each person's notifications; core apps post with OwnWing's internal key, extensions by their address and declared kinds; Home's inbox and each app's own place show it on the web, iPhone, Mac and Android; alerts by polling and background refresh, no APNs/FCM keys needed. |
| `0020-nativeserve.md` | The adaptive UI's next generation is NativeServe | accepted 2026-12-06 | The plan of 0017 becomes NativeServe, a separate open-source framework for server-driven native rendering, built from scratch with OwnWing as its first host; OwnWing keeps revision 3 until it adopts it. |

An extension's own decisions live in its `extensions/<id>/.agents/decisions/` (`tools/agent/extensions.md`
lists the extensions in this checkout). Numbers here are history: a record that moves out keeps its
number, and the number is never reused (0005 is one).
