## What this changes

<!-- One or two sentences: what a person sees or can do now. Link the issue: Fixes #123. -->

## Checks

- [ ] The checks for the areas I touched pass: `tools/scripts/agent/checks.sh <area> [<area>…]` (`--list` shows them)
- [ ] Docs: `python3 tools/scripts/agent/docs-paths.py`
- [ ] Strings go through `t("id", "English")`, and `tools/scripts/i18n/i18n check` passes
- [ ] Web and phones stay in sync: the feature ships on the web, iPhone and Android, or `tools/agent/parity.md` gets a dated "later" row
- [ ] A changed API response updates its fixture in `packages/contracts/` and the Swift and Kotlin models
- [ ] No secrets, and no real hosts, addresses or names (`example.com`, `alice`)

## Screenshots

<!-- For a screen: web, iPhone and Android, light and dark if it matters. -->
