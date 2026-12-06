# Spacing audit, before and after (2026-12-06)

The rules are in `.claude/skills/ownwing-design/references/tokens.md` § Spacing and components, and the checklist in
the skill's SKILL.md § The spacing checklist.

- `compare-<screen>-<theme>.png`: the same adaptive screen after the fix on the web (375 px), the iPhone and Android, side by side.
- `web-renderer-<screen>-<theme>-<width>-<before|after>.png`: the adaptive UI's web renderer (`packages/sdk/react`), drawn from
  `packages/contracts/ui/examples/` by `node e2e/spacing.mjs` at 375 and 1280 px.
- `web-<app>-<theme>-<width>-<before|after>.png`: each app's own components (page head and tagline, segmented controls, a
  grouped list) drawn with that app's real stylesheets (Files, Calendar, Photos, OwnWing ID): specimens, not live screens.
- `ios-ui-<screen>-<theme>-<before|after>.png`: the iPhone (`tools/scripts/agent/mac.sh sim --route ui/<screen>`), half size.
- `android-<…>-<before|after>.png`: Android's Paparazzi pictures (`app/src/test/snapshots/images/`).

The adaptive renderers' `segmented` block (the Week / Month / Year control in the `overview` pictures) is being fixed on
another branch at the same time, so these pictures still show it as `main` draws it; the core apps' own segmented
controls (the `web-<app>` specimens; the iPhone's `SegmentedPicker`; Android's `OwnWingSegmented`) follow the rule here.
