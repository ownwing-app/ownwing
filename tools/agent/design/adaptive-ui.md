# Adaptive UI: extensions draw native screens from data

Status: **accepted** (owner, 2026-12-03, choices in § 9); L1, the specification, is done
(2026-12-03): `packages/contracts/ui/README.md` makes § 2–§ 7 exact. Workstream L of the launch
(`tools/agent/design/workspace.md`). Builds on the extension contract (`tools/agent/design/extensions.md`).
The next generation's study is `tools/agent/design/adaptive-ui-next.md` (decision 0017), now the reading material of
NativeServe, a separate framework (decision 0020). OwnWing's renderers are the web's, SwiftUI on the iPhone and Compose
on Android (decision 0021).

The owner's brief (2026-12-03): an extension ("More apps") must update without a new version of the
iPhone or Android app: the extension's server describes its screens, and the apps draw them with
their own native components (SwiftUI, Jetpack Compose), and the web too. The building blocks must be
generic enough to build anything: a calendar, a board, a tracker, without a block made for it.

## 1. Why data, not code

- Web views break the rule that the phones are fully native (`AGENTS.md`).
- Downloading code is refused by the App Store (guideline 2.5.2: no downloaded code that adds or
  changes features). A **screen description is data**: the apps ship every renderer, the
  extension sends what to draw. Its expressions (§ 4) are a small, closed language, not scripting.
- So: one description per screen, from the extension's server, drawn by three renderers (SwiftUI,
  Compose, React) that ship in the apps. Updating the extension updates every device.

## 2. Two layers of building blocks

**Ready-made blocks** (fast to describe, OwnWing's look for free): `list` (sections, rows, swipe
actions, pull to refresh, infinite pages), `grid`, `detail`, `form` (text, number, toggle, picker,
date and time, colour, file and photo pickers, validation), `search`, `tabs`, `segmented`, `chart`
(line, bar, area, pie), `map` (pins, from the install's own basemap), `media` (image, video, audio,
a file preview), `empty`, `settings` (Apple Settings' structure), `sheet`, `alert`, `menu`, `toast`.

**Primitives** (compose anything): `vstack`, `hstack`, `zstack`, `grid` with spans, `scroll`
(either axis, paged, lazy), `overlay` and `absolute` (x, y, width, height from expressions: a week
view's event blocks), `spacer`, `divider`, `text` (styles from the type scale), `image`, `icon` (the
OwnWing glyph set), `shape` (rect, rounded, circle, capsule) and `path` (SVG-like commands), `fill`
and `stroke` from OwnWing's colour tokens or a validated colour, `repeat` (a view per item of a
list, with keys), `if` / `switch`, gestures (`tap`, `longPress`, `drag` with the delta and the drop
position, `pinch`), `state` (local variables), `animate` (spring or ease, on state changes).

A calendar is primitives: a `grid` repeated over a month's days; a week is a `zstack` of event
blocks placed by `absolute` with `y = minutes(start) * scale`; dragging one updates `state` live and
on drop calls the server's `move` action.

## 3. Screens, data and actions

- **The manifest** has `ui` (`{ "entry": "/api/ui/home" }`, listed on `/api/apps`); `GET <entry>` and every
  screen's path answer a screen document: `{ version, title, toolbar, state, data, body }`.
- **Data** comes with the screen or from `data` sources (`GET` endpoints of the extension, fetched
  by the renderer with the person's token, paged, refreshed by `refresh` actions or the extension's
  event stream).
- **Actions** (the only side effects): `http` (method, path on the extension, body from
  expressions; then refresh, navigate, toast or replace the screen with the answer), `navigate`
  (push a screen path, present a sheet, go back), `set` (state), `open` (a URL in the browser, or
  another OwnWing app's item), `share`, `copy`, `haptic`, `confirm` (wraps a destructive action;
  a step-up for the ones the extension marks sensitive, Face ID on the phones).
- **Sign-in and roles**: the renderer reaches the extension with the token it already trades for
  that app (`/api/auth/phone`, `ownwing-extension-signin`); the extension decides what a person
  sees, as for its JSON API.
- **Versioned**: a document names its schema version; a renderer that's older draws what it knows
  and shows a placeholder (with "update the app") for an unknown block, never crashes.

## 4. Expressions

A closed, side-effect-free language for bindings: literals, `state.x`, `item.y`, `data.z`, arithmetic,
comparison, `and`/`or`/`not`, `if(c, a, b)`, string and list helpers (`len`, `join`, `filter`,
`map`, `sort`, `slice`, `sum`), date helpers (`minutes`, `day`, `week`, `addDays`, `format` in the
person's language and time zone), number formats. No loops beyond list helpers, no I/O, bounded
evaluation (a step budget per frame). One spec, three implementations (Swift, Kotlin, TypeScript)
held equal by shared test vectors, `packages/contracts/ui/vectors.json`, like the token vectors.

## 5. Look and feel

Renderers map every block to the platform's own control (a `list` is a SwiftUI `List` on the
iPhone, Compose's lazy column on Android, the web's grouped rows), in OwnWing's design tokens, light
and dark, Dynamic Type and font scaling, VoiceOver and TalkBack labels (a block without a label is
flagged by the validator), right-to-left, the extension's accent from its manifest colour.

## 6. Offline

**Read-only cache** (owner's choice): the last version of each screen and its data is kept per
person and shown, marked as offline, when the server can't be reached; actions need a connection
and say so.

## 7. Authoring

- **JSON Schema** for screen documents, `packages/contracts/ui/schema.json`, and a validator in
  both SDKs (`packages/sdk/`): the extension's tests validate its screens; `./ownwing ext check` too.
- **SDK helpers** (TypeScript and Rust) to build documents in code with types.
- **A preview**: `./ownwing ext preview <id>` serves the web renderer against the extension's dev
  server; the iPhone simulator route `ext/<id>` draws it natively.
- **Coding agents**: the generator (`./ownwing ext new`) produces an adaptive-UI extension (Pomodoro
  under a new name: no web UI code of its own, no iPhone package); the extension skills explain the
  blocks; an MCP tool validates a screen document. "Describe it" then gives a native app on every
  device with no app release.
- **Compiled modules stay** for what blocks can't express (a terminal, screen sharing): an extension
  may ship both; the compiled module wins on the phone when present.

## 8. Order of work

| # | Piece | Model | Needs |
|---|---|---|---|
| L1 ✅ | The spec: blocks, primitives, actions, documents, JSON Schema, the expression language and its vectors, the manifest field, OwnWing registry (`packages/contracts/ui/`, `@ownwing/sdk/ui`; 2026-12-03) | Opus | — |
| L2 ✅ | The web renderer (React, OwnWing's look) + `ext preview` (`packages/sdk/react`; 2026-12-03) | Sonnet | L1 |
| L3 ✅ | The iPhone renderer (SwiftUI, in OwnWingCore: `UICore` the evaluator, documents, actions and offline cache; `UIFeature` the renderer and an `AdaptiveModule` for every extension with `ui`; 2026-12-03) | Sonnet | L1 |
| L4 ✅ | The Android renderer (Compose, `clients/android/app/src/main/java/app/ownwing/adaptive/`; 2026-12-03) | Sonnet | L1 |
| L5 ✅ | SDK builders and validators (TypeScript `@ownwing/sdk/ui`, Rust `ownwing::ui`), the example extension rewritten as adaptive (no web UI code, the SDK serves the prebuilt renderer at its root), the generator (`./ownwing ext new`: adaptive, `--ios` only for a compiled module), the `ownwing-extension-screens` skill, the gateway's `ownwing_validate_screen` tool, docs (2026-12-03) | Sonnet | L1, L2 |
| L6 ✅ | The showcase: a diet and gym app (today, a week plan, progress charts; `packages/contracts/ui/examples/fitness-*.json`, screenshots in `packages/sdk/react/shots/`) built from blocks and primitives, the app the launch film shows; no extension of its own in the repo (2026-12-03) | Sonnet | L2–L4 |

**Revision 2 (2026-12-04)** adds what a bookkeeping app needs to be built entirely from server screens: `timer` (a live counter), `document` (an invoice PDF inside the page), `table` (dense sortable columns with totals), `richtext` (a safe email or template preview from a limited format, never HTML) and gradient fills; the spec is `packages/contracts/ui/README.md` § 3 and § 4.7–4.10, the renderers follow (`tools/agent/parity.md`).

**Revision 3 (2026-12-04)** adds: the accessory, a bar across an extension's screens (a running timer, a sync status); `secret` and `tokens` fields; camera and document-scanner capture, the `download` and `capture` actions; searchable pickers over a source; Undo in a toast; donut and gauge charts, sparklines, arcs and pattern fills; row leading blocks and counting numbers; persisted device state and the screen's accent; keyboard shortcuts and badges; and the maths and parsing helpers. The spec is `packages/contracts/ui/README.md` § 2.1, § 3, § 4.4–4.12 and § 7; the renderers are in progress (`tools/agent/parity.md`).

## 9. The owner's choices (2026-12-03)

| Question | Choice |
|---|---|
| Block layers | ready-made blocks **and** low-level primitives |
| Where logic runs | the extension's server for data and actions, plus a small safe expression language on the device |
| The web | the same screen documents render on the web too: an extension can ship no web code |
| Offline | a read-only cache of the last screens and data |
