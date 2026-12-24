---
name: pomodoro-dev
description: "Use when a task names Pomodoro or touches extensions/pomodoro (OwnWing's example extension, the template `./ownwing ext new` copies): its timer, tasks, stats, settings, idle (full-screen) mode, accessory, live activity, API, words. Points to its guide and says what its screens must keep."
---

# Pomodoro

Read `extensions/pomodoro/AGENTS.md` first: Common changes says where each kind of change goes, See it how to
run and look at it. Pomodoro is the template every new extension starts from, so a change here is a change to what
`./ownwing ext new` writes: run `tools/scripts/agent/checks.sh pomodoro ext-new`.

What its screens keep, on the web, the iPhone and Android alike:

- **The frame is the renderers'**, never Pomodoro's: on the web the app shell of every OwnWing app (its logo and
  the sidebar toggle on its pale pink wall, the places Timer, Tasks, Stats and Settings in the sidebar, you at its foot; the phone's
  header and floating bar below 768 wide, whatever the height), drawn by `packages/sdk/react` from the home
  screen's `tabs`. The page is named by the open place in a large title (the document's `title` follows
  `state.tab`, `largeTitle`), as OwnWing's pages are. `ownwing-design` `references/brand.md` § 9 is the checklist.
- **Content stands on the sheet, in cards.** The timer is a card: the three phases, the ring with the digits in it, the
  rounds as joined pieces, then Reset, Start and Skip (+5 min is in the "…" menu). From 900 points wide the page is two
  columns: today, the current task and the next ones stand beside the timer; below that they follow it. Tasks and Stats
  are laid out the same way. Only a phone on its side (wider than tall and under 500 points tall) puts the ring beside
  the controls. Nothing is pinned to a far edge with empty space between.
- **Full screen (idle mode, `/api/ui/idle`) is dark by default**, true black, for the battery and the night, whatever
  the app's or OwnWing's appearance. The sun beside Close switches that full screen to light (the moon back), remembered
  on the device per app; it never changes the app's or OwnWing's light or dark. The renderers do this for every
  ambient screen (`packages/contracts/ui/README.md` § 2.3): the screen itself only uses tokens (ink, ink2, the accent
  for the ring), never a fixed colour.
- **Look at it before calling it done**: the web at 375, 768 and 1280 wide, light and dark, the sidebar open and
  closed, and full screen dark and light (`./ownwing ext preview pomodoro`, Playwright screenshots); the iPhone with
  `tools/scripts/agent/mac.sh sim --route ext/pomodoro`; Android with `PomodoroShotsTest`. The pictures live in
  `docs/screenshots/pomodoro/`.
- **Its listing follows its screens**: a change to `src/screens.ts`, `src/live.ts`, `scripts/demo-data.mjs`, the
  icon or the manifest makes `store/` stale (`pomodoro-listing` fails); make it again with `ownwing-app-listing`
  (`tools/scripts/app-listing/make.sh extensions/pomodoro`) before committing, unasked.

Then, as the change needs: `ownwing-extension-screens` (blocks, expressions, actions), `ownwing-design` (the app
shell, tokens, the spacing checklist), `ownwing-i18n` (its words), and finish with `ownwing-workflow`.
