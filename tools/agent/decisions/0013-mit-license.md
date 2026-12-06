# 0013 · OwnWing is MIT-licensed

Date: 2026-12-04 · Status: accepted (owner's decision, 2026-12-04) · Supersedes: the AGPL-3.0 licence
of the open-source readiness work (`tools/agent/design/ownwing.md` § Public readiness)

OwnWing went open source under the GNU AGPL v3.0. Before the public launch the owner chose a
permissive licence instead: the point of opening it is that people build their own apps on it, at
home or in products, and feel it is theirs to use and improve.

## Decision

- **MIT License** for the whole repository (`LICENSE`, "Copyright (c) 2026 OwnWing contributors"),
  and every package's own metadata: `license = "MIT"` in the Cargo manifests, `"license": "MIT"` in the
  npm packages (the SDKs, the installer, the example extension), F-Droid's `License: MIT`.
- Contributions are accepted under the same licence (`CONTRIBUTING.md`).
- Every commit before this decision is the owner's own, so the relicensing needs no one else's consent.
- Bundled third-party material keeps its own licence (fonts under the OFL, Material Symbols under
  Apache-2.0, the film's music under CC BY 4.0), listed where each is used.

## Consequences

- Anyone may run a modified OwnWing as a service without publishing their changes; the project gives
  that up in exchange for adoption and contributions.
- The README, the website, the store text and the launch copy say "MIT".
