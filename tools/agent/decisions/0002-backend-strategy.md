# 0002 · One stack: Rust servers + React/Vite web apps, converged one app at a time

Date: 2026-11-29 · Status: accepted (replaces the same-day "contract now, Rust when it pays")

## Context
Luma is a Rust (axum) server that serves a React + Vite SPA. The two other apps (extensions
since) are Next.js. Next.js Server Actions let web pages bypass the JSON API the iPhone uses, which makes
web ↔ iOS drift easy; two server languages and two frontend frameworks double the upkeep. The
owner chose to standardise on one stack (2026-11-29).

## Decision
Every app converges on **Luma's shape**:
- **Server:** Rust, axum + tokio, serde; SQLite (rusqlite) or Postgres (sqlx) for data. One binary
  per app that serves the JSON API **and** the built web app.
- **Web:** React 19 + Vite SPA (TypeScript, Tailwind where the app uses it, GSAP for motion),
  talking only to the same JSON API as the iPhone.
- **Contracts:** response types live in Rust and are checked against `packages/contracts/<app>/`; web and
  Swift models follow them (later generated: ts-rs / OpenAPI → TypeScript and Swift).
- **Shared web package** (later): design tokens, charts and motion used by all three web apps.

Order, smallest risk first:
1. **The smaller Next.js app** (2026-11-29; an extension since): Rust server + Vite web. Cookies and layout prefs
   stay byte-compatible so no device is signed out by the switch.
2. **Shared web UI package.**
3. **The larger Next.js app** (an extension since): first move the web UI off Server Actions onto
   `/api/v1` (immediate parity win), then port the API to Rust endpoint by endpoint behind the same
   contract; its domain engine last, with its tests carried over as golden cases. Postgres and the data stay as they are.

## Consequences
- Until step 3 ends there are two server languages; the contract fixtures keep the iPhone
  unaffected by each port.
- Next.js-specific features (Server Components, Server Actions, `next/font`) are replaced with
  plain SPA equivalents; nothing user-visible may be lost (tools/agent/parity.md).
