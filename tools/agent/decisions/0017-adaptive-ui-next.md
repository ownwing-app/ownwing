# 0017 · Adaptive UI, next: compiled-code fidelity from data on four renderers

Date: 2026-12-06 · Status: **accepted** (owner, 2026-12-06: every recommendation, D1–D9; Windows stays WinUI 3); amended by 0020 (the work moves to NativeServe) · Design:
`tools/agent/design/adaptive-ui-next.md` · Builds on: `tools/agent/design/adaptive-ui.md`, `packages/contracts/ui/README.md`
(version 1, revision 3)

## Context

On 2026-12-06 the owner decided two things.
- An extension's own web app stays as it is.
- The native clients draw every extension from what its server sends: the iPhone, Android, the Mac and Windows. The
  apps can't be updated for each new extension, and the result must feel exactly like compiled SwiftUI, Jetpack
  Compose and WinUI 3, animation included.

The web renderer stays first-class for extensions without a web app of their own.

What stands in the way:
- **Apple.** No downloaded code that changes features (App Review 2.5.2). No native APIs exposed to downloaded
  software (4.7.2). Interpreted code only if it keeps the app's purpose (Developer Program License Agreement
  § 3.3.1(B)).
- **OwnWing.** No web views on the iPhone.

Revision 3 already draws a private bookkeeping extension's 59 screens at 98 % exact. Measured against what a compiled
SwiftUI screen can do (148 capabilities), it covers 49 %: motion, gestures, materials, layout idioms and system
surfaces are the gaps.

## Decision

1. **Evolve version 1** through revisions 4–9.
   - Every addition is additive.
   - A document declares `requires`, and renderers send `X-OwnWing-UI-Revision`.
   - The SDKs lower a document on the server for apps up to three revisions behind; older apps show "Update the app".
2. **One runtime, four renderers.** A Rust crate, the UI core in `packages/crates/ui-core` (planned), holds:
   - the document model;
   - the expression evaluator with ICU4X formatting;
   - dependency-tracked state that hands renderers deltas;
   - data sources, the cache, the action runner, machines and the motion maths.

   Where it runs:
   - It is linked into the iPhone, Mac, Android and Windows apps through UniFFI and a C ABI.
   - It **replaces** the Swift and Kotlin evaluators, which are removed per app as each moves onto it.
   - The web keeps the TypeScript runtime (the reference and the authors' SDK); the vectors hold the two equal.
3. **Native renderers only:**
   - SwiftUI on the iPhone, iPad and Mac;
   - Compose with Material 3 Expressive on Android;
   - **WinUI 3 in C#** (Native AOT, Composition for motion) on Windows, as one Windows app that also holds the tray and
     sync;
   - React on the web.

   A Rust renderer on Microsoft's preview `windows-reactor` is spiked first.
4. **Fidelity is measured.** It has five measures:
   - F1, the checklist;
   - F2, pixels at rest;
   - F3, motion traces;
   - F4, the accessibility tree;
   - F5, frame cost.

   F2–F5 come from a twin suite of twelve screens hand-written in each toolkit and once as documents. Targets:
   - F1: 49 % → 91 % on the iPhone, 89 % on Android, 88 % on Windows, 89 % on the web;
   - F2: SSIM ≥ 0.99;
   - F3: within 2 %;
   - F4: equal trees;
   - F5: hitches ≤ 5 ms/s.
5. **Motion as data:**
   - intents drawn with each platform's own motion system, and exact springs and curves held by vectors;
   - composable transitions;
   - required layout animation;
   - `match` and zoom navigation;
   - keyframes;
   - gesture-tracked values released with the finger's velocity;
   - drive tables mapping scroll and gestures to visual properties per frame, without the expression language.
6. **Logic stays closed:**
   - `computed` values, optimistic updates and finite state machines as tables;
   - no user-defined functions, no recursion, no scripting, no WebAssembly or shader source in documents.
7. **dotLottie** is the one embedded animation format, with expressions switched off.
8. **Native islands** are the escape hatch: one compiled view per block, with a `fallback`, under published criteria
   and a promotion rule (two extensions needing one makes it a block). Whole compiled modules stay for apps that are
   all island.
9. **Order:**
   - foundations: the harness, negotiation, the core;
   - Windows and the Mac to revision 3, in a parallel lane;
   - then motion, interaction, look, structure, assets and logic, and the surfaces beyond the screen.

   Each phase ships on the web, iPhone and Android together. Windows follows one phase behind with dated cells in
   `tools/agent/parity.md`.

## Consequences

- **What it costs.** About 120 engineer-weeks, roughly 7–9 months with parallel agent lanes. Motion reaches three
  platforms in about 2½ months.
- **What goes.**
  - The Swift and Kotlin evaluators and the Windows tray-only binary are removed when their replacements land.
  - The earlier `animateLayout`, motion-vocabulary and `lottie` proposals are superseded.
  - The spec's "a document doesn't say which revision it needs" becomes `requires`.
- **New in the repository:**
  - a Windows toolchain (C#, .NET, Windows App SDK) with a check that runs on a Windows machine or CI runner;
  - the UI core crate;
  - the twin suite;
  - a Windows tree and skill.
- **What stays out.** Seven capabilities stay out of reach without compiled code: custom layout algorithms, custom
  fonts, custom rotors, device APIs, background work and picture in picture, and high-rate custom rendering. They go
  to native islands or modules.
- **App Review risk** stays low. Documents remain a closed, data-only vocabulary in the class of Yandex's DivKit and
  Microsoft's Adaptive Cards; state machines, the most debatable piece, ship last and are optional.

## Alternatives rejected

- **A version 2 reset:** forces every extension to migrate for no meaning change.
- **A runtime port per platform:** four implementations once Windows comes.
- **Compose Multiplatform and Flutter:** they draw their own widgets, so they are not SwiftUI or WinUI.
- **React Native, Lynx, Valdi, Treehouse:** downloaded code, their own element sets, or discontinued.
- **Remote Compose:** Android-only alpha.
- **Rive as the asset format:** a proprietary editor, scripts in files, and no first-party Windows runtime.
