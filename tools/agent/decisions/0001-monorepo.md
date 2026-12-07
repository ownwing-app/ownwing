# 0001 · One repository for every app, web and iOS

Date: 2026-11-29 · Status: accepted

## Context
Luma and two other apps (extensions since) were three repos (one local-only), each with its own agent notes,
skills and checks. The owner wants one native iOS app holding all of them, kept in sync with the
web apps, and an agent that knows which context a task needs without reading everything.

## Decision
- One repository (this one) holds `apps/<app>` (web + server, unchanged structure),
  `clients/ios/` (the Home app), `packages/contracts/` (shared response fixtures) and `agent/` (context).
- Each app's full history was merged in with paths rewritten to `apps/<app>/` (`git log -- apps/photos` works).
- Each app keeps its own toolchain, lockfile and deploy script; there is no root package manager
  or workspace tool. CI is one workflow per app, path-filtered.

## Consequences
- A feature that spans web and iOS is one commit and one review.
- The old per-app repositories and checkouts are superseded.
- Deploy scripts still run from each app folder; nothing on a running install changed.
