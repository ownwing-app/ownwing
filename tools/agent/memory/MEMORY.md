# Memory index

The product's facts and decisions. An install's own facts live in `local/memory/` (git-ignored),
see `local/AGENTS.md` if present. An extension's own facts live in its `extensions/<id>/.agents/memory/`
(`tools/agent/extensions.md` lists the extensions in this checkout).

- [OwnWing](ownwing-id.md) — the one sign-in (ownwing.<domain>, OpenID Connect) for every app, web + iPhone; no per-app passwords
- [Multi-user](multi-user.md) — family accounts (ADR 0006): the owner keeps sub "owner", one partition per person, <users>/<name>
- [Native-only iPhone](ios-native-only.md) — SwiftUI everywhere (an extension's module too, whatever it shows), web first-class, web ↔ iOS in sync
- [Design language](ownwing-design-language.md) — a house of your own, every app a room in its flat colour, flat drawings without outlines; what the owner refused
- [iOS builds](ios-builds.md) — on a Mac over SSH (tools/scripts/agent/mac.sh); Core tests in swift Docker on Linux; locked keychain = ask
- [Local checks](local-checks.md) — run checks locally before a commit; Actions runs after, slower (tools/scripts/agent/checks.sh, swift.sh, cargo.sh)
- [Files](files.md) — the drive (ADR 0007): My Drive is the whole <users>/<name>/, a scoped Space per person, an extension's managed app folder read-only
- [Languages](i18n.md) — English by default, others only when someone asks; English in the code, a hash-keyed translation memory; one language per person in OwnWing, English with a notice where an app lacks it
- [Photos](photos-app.md) — photos on the plain files, ML on the GPU, the Desk sorter, phone backup, safe testing
