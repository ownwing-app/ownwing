# Adaptive UI, next: compiled-code fidelity from data on SwiftUI, Compose, WinUI 3 and the web

Status: **accepted**, then **moved** (owner, 2026-12-06). The work is now NativeServe, a separate framework built from
scratch (decision 0020); this document is its reading material. Accepted with every recommendation of § 10 and
Windows on WinUI 3; the record is
`tools/agent/decisions/0017-adaptive-ui-next.md`. Builds on `tools/agent/design/adaptive-ui.md` (the accepted
design) and `packages/contracts/ui/README.md` (the specification, version 1 revision 3). Nothing here is built yet:
it is the design and the feasibility study for the next generation of the adaptive UI. The renderers and the spec
change only when a phase of § 9 starts. Decision 0021 (2026-12-08) supersedes its Mac and Windows parts for OwnWing:
OwnWing's clients are the web, the iPhone and Android, so WinUI 3 and the Mac below are NativeServe's material, not
OwnWing's plan.

## 0. On one page

**The goal.** An extension's server sends a screen, and OwnWing's apps draw it as if it were compiled code:
- SwiftUI on the iPhone, the iPad and the Mac;
- Jetpack Compose with Material 3 Expressive on Android;
- **WinUI 3** with Fluent on Windows;
- OwnWing's React renderer on the web.

The apps are never updated for a new extension: an extension's screens must look and move like that platform's own
compiled screens, and nothing in the app changes for it.

**The constraint.** Apple forbids downloading code that adds features (App Review 2.5.2). It also forbids exposing
native APIs to downloaded software without Apple's permission (4.7.2). Interpreted code may be downloaded only if it
keeps the app's purpose (Developer Program License Agreement § 3.3.1(B)). OwnWing's own rule adds: no web views on the
iPhone. So the apps ship four renderers and a runtime, compiled in, and extensions send data.

**What "compiled fidelity" means** (§ 2) is measured five ways:
- **F1, expressible:** a checklist of 148 things a compiled SwiftUI screen can do;
- **F2, the same at rest:** pixels;
- **F3, the same in motion:** animation curves and frames;
- **F4, the same to assistive technology:** the accessibility tree;
- **F5, the same cost:** frame time and hitches.

F2–F5 compare a *twin suite*: twelve reference screens written once by hand in each platform's own toolkit and once
as documents.

**The numbers (F1).**

| | Revision 3 today | After this plan | Never, without compiled code |
|---|---|---|---|
| iPhone (SwiftUI, the reference) | **49 %** | **91 %** | 7 of 148 items (4.7 %), and 14 partial |
| Android (Compose) | 49 % | 89 % | |
| Windows (WinUI 3; no renderer yet) | 0 % | 88 % | |
| Web (React) | 50 % | 89 % | |

The 49 % is *capability* coverage. Real apps use the common half far more than the rare half. The private
bookkeeping extension's audit (59 screens, 71 interactions, against revision 3) found:
- **today:** 98 % of its screens and 94 % of its interactions expressible exactly;
- **after this plan:** 98 % and 97 %; what remains is a browser rule, not a gap.

**The architecture, in eight decisions** (§ 3):
1. **Evolve version 1; don't fork a version 2.** Revisions 4 to 9 are additive. A document may say which revision it
   `requires`, and the SDK lowers it for older apps on the server.
2. **One runtime, four renderers.** A Rust core, `ui-core`, holds the document model, the expression
   evaluator, state with fine-grained dependency tracking, data sources, the cache, the action runner and the motion
   maths. It is linked into the iPhone, Mac, Android and Windows apps, and replaces the Swift and Kotlin ports.
   - Rendering stays fully native: SwiftUI, Compose and WinUI 3 widgets.
   - The web keeps the TypeScript runtime, which is also the authors' SDK. The vectors hold the two equal.
3. **A view tree with a canonical modifier chain.** A block is a view, its common properties are modifiers in one
   fixed order, nesting gives any other order, and `environment` cascades like SwiftUI's. Identity (`key`, `match`) is
   treated as part of fidelity, because SwiftUI's and Compose's animations depend on it.
4. **Motion as data.** It has:
   - intents (`smooth`, `snappy`, `bouncy`) drawn with each platform's own motion system;
   - exact springs and curves, held equal by vectors;
   - transitions as composable effects;
   - automatic layout animation;
   - shared geometry (`match`) and zoom navigation;
   - keyframe tracks;
   - gesture-tracked values that release with the finger's velocity;
   - **drive tables**: piecewise maps from scroll or gesture to visual properties, evaluated per frame without the
     expression language. These map to SwiftUI's `visualEffect`, Compose's `graphicsLayer`, WinUI's
     `ExpressionAnimation` and CSS scroll timelines.
5. **Logic stays closed.** It gains `computed` values, optimistic updates and finite state machines as data. There are
   no user-defined recursive functions, no loops beyond list helpers, and no new native capability reachable from a
   document.
6. **dotLottie** is the one embedded animation format: an open spec, MIT runtimes on one Rust core everywhere
   (Windows included), and declarative state machines. Its expressions are always switched off.
7. **Platform branches are rare and explicit.** The vocabulary is semantic first (`primaryAction` is a toolbar button
   on iOS, a floating action button on Android, a command bar button on Windows). `variants` override properties per
   platform when a product truly needs it.
8. **The escape hatch is a *native island*.** A compiled view an extension ships for one block (a terminal, a remote
   screen), placed inside an otherwise adaptive screen, with a `fallback` where it isn't compiled in. Whole compiled
   modules remain for the rare app that is all island.

**Feasibility** (§ 8): about 120 engineer-weeks across eight phases (0–7).
- With agents working the four renderers in parallel lanes, that is roughly 7–9 months of calendar time.
- The biggest risks: building WinUI 3 needs Windows (CI on a Windows runner); Compose's shared elements need an
  animation scope around every swap; the web's layout animation must be done by hand (FLIP).
- None of these blocks the plan.

## 1. The brief, the rules, the stores

The owner's decisions of 2026-12-06:
- **An extension's own web app stays as it is**, with all its animation: the web redeploys freely.
- **The native clients must draw extensions from what the server sends**: the iPhone, Android, the Mac and Windows.
  The apps can't be updated for every new extension.
- **The native result must feel exactly like compiled SwiftUI, Compose and WinUI**, animation included.
- **The web renderer stays first-class.** It draws every extension that has no web app of its own (Links and every
  extension the generator writes). It also draws documents from any server whose web app is the renderer.

Rules that shape every choice:

| Rule | What it means here |
|---|---|
| iOS is fully native (AGENTS.md) | no `WKWebView`, not even for one block; a native island is compiled Swift |
| No legacy | each revision may replace a property only by removing the old one in the same change; this plan replaces the Swift and Kotlin evaluators with the Rust core and removes them |
| Parity | every phase ships on the web, the iPhone and Android together (`tools/agent/parity.md`); Windows and the Mac join as columns of the table when their renderers start, with dated "later" cells until they catch up |
| Core never names an extension | the stress case is "the private bookkeeping extension"; the core's docs never name it |

What the stores say. The text is quoted in § 7.2, with sources.

- **Apple 2.5.2**: no downloading or executing code "which introduces or changes features or functionality of the
  app".
- **Apple 4.7**: HTML5 and JavaScript mini apps and plug-ins are allowed, under rules 4.7.1–4.7.5. Rule 4.7.2:
  "Your app may not extend or expose native platform APIs or technologies to the software without prior permission
  from Apple" (reworded 2025-11-13).
- **Developer Program License Agreement § 3.3.1(B)**: interpreted code may be downloaded if it:
  - doesn't change the app's primary purpose;
  - doesn't bypass the sandbox;
  - doesn't create a storefront.
- **Google Play**: no downloaded dex, JAR or `.so`. Interpreted code is allowed when it has only "indirect access to
  Android APIs".
- **Microsoft Store** (Windows): its policies permit interpreted content but forbid downloading code that changes the
  product's described behaviour; [unverified wording, § 7.2]. A self-built or sideloaded Windows app has no store rule
  at all.

**Where screen documents sit** (§ 3.15 argues it):
- They are data drawn by a fixed, compiled renderer.
- Their expressions are a closed, pure language with host functions only, the same class as Yandex's DivKit
  expressions and Microsoft's Adaptive Cards templates, which ship in store apps.
- A document reaches only actions the app designed and compiled in. It never gains a native API.

This is the safest end of the range, and the reason this design never adds:
- a scripting language;
- WebAssembly in documents;
- shader source;
- Lottie expressions.

## 2. Fidelity, defined

### 2.1 Five measures

| # | Measure | Test | Target |
|---|---|---|---|
| F1 | **Expressible** | the checklist (§ 2.3, appendix A): what a compiled SwiftUI screen can do, each marked ✅ (a document says it exactly), 🟡 (with a stated compromise) or ❌ | 91 % after the plan (✅ = 1, 🟡 = ½) |
| F2 | **The same at rest** | the twin suite (§ 2.2): each document drawn next to its hand-written twin, light and dark, three text sizes, compared by SSIM | SSIM ≥ 0.99 on every twin screen; every difference named in the spec as a platform choice |
| F3 | **The same in motion** | the twin's and the renderer's animated properties logged every frame by a probe (planned), for each scripted interaction (tap, push, drag, release, scroll) | every sampled value within 2 % of the twin; gesture thresholds within one frame at 120 Hz |
| F4 | **The same to assistive technology** | the accessibility tree dumped from both (XCUITest's element tree, Compose's semantics tree, UI Automation on Windows, the browser's accessibility tree on the web) | equal labels, traits and roles, values, custom actions and reading order |
| F5 | **The same cost** | Instruments' hitch ratio and SwiftUI instrument, Macrobenchmark's `FrameTimingMetric`, Windows Performance Analyzer, Chrome's performance panel, over the same scripts on reference devices | hitch ratio ≤ 5 ms/s (Apple's "good"), frame time within 10 % of the twin, memory within 30 MB of the twin |

F1 is a design property: this document measures it. F2–F5 are properties of the code. The renderers don't exist in
the proposed form yet, so they are **not measured today**. Phase 0 (§ 9) builds the harness, and its first run sets
the baseline that every later phase must hold or raise.

### 2.2 The twin suite

Twelve reference screens are each written by hand in SwiftUI, Compose, WinUI 3 (C#, XAML) and React. Each is also
written once as a document. Together they cover the checklist's areas:

| # | Twin | Exercises |
|---|---|---|
| 1 | Settings | grouped lists, toggles, pickers, navigation links, large title |
| 2 | Inbox | swipe actions, context menu with preview, pull to refresh, paging, selection mode |
| 3 | Gallery → detail | lazy grid, `match`, zoom navigation, pinch |
| 4 | Editor form | fields, focus, validation, keyboard bar, sheet with detents |
| 5 | Overview | charts with selection, gauges, counting numbers, gradients, materials |
| 6 | Planner week | `absolute`, drag with release velocity, haptics at thresholds |
| 7 | Onboarding | paged scroll, scroll-driven parallax, keyframes, Lottie |
| 8 | Card stack | gesture-tracked values, springs, layout animation, reorder |
| 9 | Search | scopes, suggestions, tokens, results animating in |
| 10 | Wide layout | `split` list-detail and inspector on iPad, a Mac window, a Windows window, a desktop browser |
| 11 | Media player | the accessory, glass, symbol effects, content transitions |
| 12 | A11y torture test | Dynamic Type at its largest, VoiceOver, TalkBack and Narrator, custom actions, adjustable elements, right to left |

The twins live with the vectors, in `packages/contracts/ui/twins/` (planned). Each one carries:
- the document;
- its scripted interactions;
- the four hand-written screens;
- the recorded baselines.

They are the conformance suite for *drawing*, as `packages/contracts/ui/vectors.json` is for computing.

### 2.3 The checklist (F1)

148 capabilities in twelve areas. Appendix A lists every row with its SwiftUI API, its Compose counterpart, today's
status, the proposed status, the revision that brings it, and how. The counting rule:
- ✅ = 1, 🟡 = ½, ❌ = 0;
- a platform with no counterpart (haptics on a PC) leaves the row out of that platform's denominator;
- a native idiom counts ✅: compiled WinUI has no bottom sheet, so a dialog where SwiftUI has a sheet is fidelity to
  WinUI.

| Area | Items | Today | After | Out of reach |
|---|---|---|---|---|
| A. Layout | 17 | 50 % | 91 % | 1 |
| B. Text | 9 | 50 % | 89 % | 1 |
| C. Images, symbols, drawing | 10 | 40 % | 90 % | 0 |
| D. Visual effects | 10 | 35 % | 95 % | 0 |
| E. Motion | 18 | 36 % | 97 % | 0 |
| F. Gestures and input | 13 | 54 % | 92 % | 0 |
| G. Controls | 15 | 67 % | 100 % | 0 |
| H. Lists and collections | 8 | 62 % | 100 % | 0 |
| I. Navigation and presentation | 13 | 58 % | 100 % | 0 |
| J. State, data, logic | 11 | 59 % | 91 % | 0 |
| K. Accessibility | 7 | 50 % | 86 % | 1 |
| L. Platform and system | 17 | 35 % | 62 % | 4 |
| **All** | **148** | **49 %** | **91 %** | **7** |

**Per platform after the plan** (each against its own compiled toolkit):

| Platform | After | Rows counted | Where it draws less than the iPhone |
|---|---|---|---|
| iPhone, iPad, Mac (SwiftUI) | 91 % | 148 | — |
| Android (Compose) | 89 % | 148 | symbol rendering modes and effects (approximated on Material Symbols' axes), blur behind (a tonal surface), section index, menu previews, widgets and live updates partial, no rotors |
| Windows (WinUI 3) | 88 % | 145 | symbol modes and effects, rounded font design, shared geometry *within* a screen (navigation's connected animation is exact), sheets with detents (a dialog or flyout is the idiom), maps, camera and scanner, chart selection, swipe with a mouse; no haptics, no Live Activities |
| Web (React) | 89 % | 142 | symbol modes and effects, section index, menu previews, rounded font design, camera opening without a tap, swipe actions on a pointer (a menu), pull to refresh with a mouse; no haptics, widgets, intents or system search |

The progression per phase (cumulative, iPhone):
- revision 3: 49 %;
- motion (revision 4): 56 %;
- interaction (5): 63 %;
- look (6): 71 %;
- structure (7): 83 %;
- assets, logic and islands (8): 88 %;
- beyond the screen (9): 91 %.

### 2.4 The ceiling, and why it isn't 100 %

Seven rows stay ❌ because closing them needs code from the extension:
- **A custom `Layout` algorithm, and custom fonts.** By design: the platform's fonts are OwnWing's look (§ 11 of the
  spec).
- **Custom rotors.** iOS-only, with no Android twin.
- **Picture in picture and background audio, device APIs (Bluetooth, NFC, HealthKit, AR, a custom camera UI), and
  background work.** Native islands or modules (§ 4).
- **High-rate custom rendering.** A terminal, a remote screen, games, 3D: native islands or modules.

Fourteen rows stay 🟡: a closed vocabulary can approximate them but not equal them. Examples:
- free immediate-mode drawing (paths, not a draw loop);
- shaders (a catalog of named effects, not shader source);
- clock-driven per-frame drawing;
- arbitrary gesture graphs;
- arbitrary algorithms on the device (bounded expressions);
- widgets and Live Activities (a subset of blocks);
- offline writes (an opt-in outbox).

Where a row is ✅, the drawn result can reach F2–F5 parity, because the renderer *is* compiled SwiftUI, Compose or
WinUI: a document's `list` is a SwiftUI `List`. The residual risks are in the renderer, not the format:
- **Identity churn:** a re-evaluated expression must not give a view a new identity, or SwiftUI cancels its
  transition.
- **Type erasure:** `AnyView` everywhere defeats SwiftUI's structural diffing; § 3.3 says how to avoid it.
- **Per-frame work:** expressions on the hot path; § 3.6.8 moves per-frame work into drive tables.

The twin suite exists to catch exactly these.

## 3. The architecture

### 3.1 Shape: an evolution of version 1

**Revisions 4 to 9 of version 1, not a version 2.** Everything this design adds fits within version 1:
- new blocks and properties;
- `animate` taking richer values;
- `transition` taking an object;
- new roots (`gesture`, `computed`, `machine`);
- new actions.

Revision 3 documents stay valid and mean the same thing. That is what § 13 of the spec promises within a version, and
it spares every extension a migration.

A replacement removes what it replaces. Three things go:
- **The Swift and Kotlin evaluators**, `UICore`'s `Expr` family in `clients/ios/Packages/OwnWingCore/Sources/UICore/`
  and the Kotlin `adaptive/expr/` (planned removal). They give way to the Rust core (§ 3.2) once each app runs on it.
  No period of two evaluators per app.
- **The `animateLayout` and motion proposals written for the bookkeeping audit (G8) and the separate `lottie`
  proposal.** They were never in the spec; this design supersedes them.
- **"The document doesn't say which revision it needs"** (§ 13 of the spec). It becomes `requires`, with lowering on
  the server (§ 3.14). The placeholder for an unknown block stays for the case lowering can't fix.

A version 2 would be justified only by a meaning change that can't be added beside the old one. None is needed:
- The flat common properties already *are* a modifier chain in a fixed order (§ 3.3), and nesting gives every other
  order.
- `animate` keeps its object form and gains intents.
- The gesture model gains `track` without changing `change`.

### 3.2 One runtime, four renderers

Today three runtimes compute the same thing:
- the TypeScript reference (`@ownwing/sdk/ui`, which the web renderer uses);
- a Swift port (`UICore`);
- a Kotlin port (`clients/android/app/src/main/java/app/ownwing/adaptive/`).

The 718 expression cases of `vectors.json` and its other sections hold them equal. Windows would make a fourth port,
and the Mac shares the Swift one. Every new helper, rule and limit is written three or four times, and the CLDR words
still differ per platform (the `loose` vectors).

**`ui-core`, a Rust crate in `packages/crates/ui-core` (planned).** It is linked into the iPhone, Mac,
Android and Windows apps:

| In the core (Rust, written once) | In each renderer (native, written per platform) |
|---|---|
| the document model: decoding, lenient checks, `use` styles, `variants` resolution, lowering | the view for every block, in SwiftUI, Compose, WinUI 3 |
| the expression language: parser, evaluator, helpers, dates and DST, the step budget | native animation: `withAnimation`, `Animatable`, Composition animations |
| formatting through **ICU4X**: one CLDR for every native platform, which ends most `loose` vectors | gestures and their velocity, focus, keyboard |
| state with fine-grained dependency tracking (signals): a `set` re-evaluates only the expressions that read what changed, and the core hands the renderer a *delta*, node and property → new value | navigation containers, sheets, menus, toolbars |
| `computed`, machines, optimistic updates and their rollback | accessibility trees |
| data sources: paging, intervals, events, patches; the action runner (`http`, `set`, `refresh`, … in order, `catch`) | platform services: camera, scanner, step-up (Face ID, BiometricPrompt, Windows Hello), files, share, haptics |
| the offline cache and persisted state, in a folder the host gives, under the platform's file protection | the transport (`URLSession`, OkHttp, WinHTTP) behind one call the core makes: the apps already hold the tokens, the local CA's trust and the proxy settings |
| motion maths: spring, curve and keyframe sampling for the vectors and for renderers whose native springs differ; drive-table interpolation; arcs to Béziers; fills and the ink rule; the table's sort; rich text checks; shortcut parsing | the frame loop for drive tables, where the platform has no declarative hook |

How it reaches each app, and the web:
- **iPhone and Mac.** Bindings by UniFFI for Swift, through an `.xcframework`.
- **Android.** UniFFI for Kotlin, a `.so` per ABI built with `cargo-ndk`.
- **Windows.** C# bindings through the C ABI (UniFFI's C# generator or `csbindgen`, § 3.17).
- **The web keeps the TypeScript runtime.** It is the reference implementation and the authors' SDK (`serve()`,
  `validate()`), and it must stay dependency-free in Node and browsers.
- So two implementations stay, held equal by the vectors, where today there are three and Windows would make four.
  Compiling the core to WebAssembly for the web renderer is option B (§ 10, D2): one evaluator, for a download of a few
  hundred kilobytes.

The repository already runs this pattern:
- the desktop sync engine is one Rust library with a native shell on the Mac (clients/desktop/engine) and on
  Windows;
- the Rust SDK already parses expressions (`packages/sdk/rust/src/ui/`), and the core grows from it.

Precedents elsewhere (§ 7.1, § 7.4): Matrix's rust-sdk drives Element X's SwiftUI and Compose apps through UniFFI, and
Mozilla's application-services and Bitwarden's SDK do the same. LiveView Native's server-driven clients had a UniFFI
Rust core. Nativeblocks' 2026 core SDK repository is one too; its docs don't say so.

**The hot path.** A drag's `change` sets state up to 120 times a second. One call into the core, the dependents
re-evaluated and the delta returned costs microseconds, far under the 8.3 ms frame. Drive tables (§ 3.6.8) skip even
that.

**How each renderer applies deltas:**
- **SwiftUI** holds one `@Observable` node per block. A delta writes only the changed properties, so Observation
  invalidates only the views that read them.
- **Compose** holds `mutableStateOf` per node property.
- **WinUI** sets dependency properties on the node's control.

### 3.3 The document model: views, a modifier chain, environment, identity

A document is a tree of **blocks**; a block is a view (SwiftUI) or a composable (Compose) or a control (WinUI). Its
common properties (§ 4.1 of the spec) are **modifiers applied in one canonical order**, the same on every platform:

1. layout: `padding`, then the frame (`width`, `height`, `min*`, `max*`, `aspectRatio`);
2. decoration, back to front: `background` (a fill or a material), `border`, `shadow`, then `clip` and `mask`;
3. filters (revision 6): `filters`, `blend`;
4. transforms, which never change layout: `offset`, `rotation`, `rotation3d`, `scale` around `anchor`, `opacity`;
5. behaviour: gestures, `menu`, `a11y`, `animate`, `transition`, `match`.

Any other order is a nesting:
- SwiftUI's `.padding().background().padding()` is a block with a background inside a block with padding;
- a margin is a wrapping `vstack` with `padding`.

This keeps documents canonical (one way to say each thing) and renderers simple. It loses nothing: a modifier chain
*is* a nesting of views.

**Environment** (revision 6). `environment` on any block sets values its whole subtree inherits, as SwiftUI's
`.environment`, Compose's `CompositionLocal` and XAML's inherited properties do:
- `tint`: the accent of controls;
- `font`: a style and a `design`;
- `controlSize`;
- `animate`: the default motion of the subtree;
- `colorScheme`: force light or dark on a hero;
- `symbolMode`;
- `textScale`: a cap on Dynamic Type for a dense widget, at least `xxxLarge`.

**Styles** (revision 6). The document's `styles` map names property sets (`"card": {padding, background,
cornerRadius, shadow}`). A block's `use: ["card"]` applies them under its own properties. Documents get shorter, and
the 512 KiB limit lasts longer.

**Identity is fidelity.**
- **Every platform.** SwiftUI's transitions and `matchedGeometryEffect`, Compose's `animateItem` and shared
  elements, and WinUI's implicit animations all depend on a view keeping its identity across updates.
- **The rules:**
  - a `repeat` item's identity is its `key`;
  - a block's is its path in the tree, plus its `key` where one is given;
  - an expression's new value never gives a block a new identity;
  - `if`, `switch` and `repeat` are the only things that insert and remove.
- **SwiftUI.** The renderer dispatches block types through a `@ViewBuilder` switch over an enum, which keeps the
  structure as `_ConditionalContent`, rather than wrapping each block in `AnyView`. It applies `.id(key)` only where
  the document gives a key.

### 3.4 Layout (revisions 6 and 7)

Stacks, grids, `absolute`, `scroll`, frames, `grow` and right-to-left stay as they are. What changes:

| Addition | What | SwiftUI | Compose | WinUI 3 | Web |
|---|---|---|---|---|---|
| `flow` primitive | wrapping rows (chips, tags), `spacing`, `lineSpacing`, `align` | a `Layout` in the renderer | `FlowRow` | a wrapping `ItemsRepeater` layout (`UniformGridLayout` is close; a custom `VirtualizingLayout`) | `flex-wrap` |
| `fits` primitive | the first child that fits the space on an axis | `ViewThatFits(in:)` | `SubcomposeLayout` measuring in order | a custom `Panel` measuring in order | a `ResizeObserver` and measurement |
| `safeArea` | `ignore`, `ignoreTop`, `ignoreBottom` on a block (a hero under the bar) | `.ignoresSafeArea(edges:)` | `WindowInsets` consumed | the title bar's height (`ExtendsContentIntoTitleBar`) | `env(safe-area-inset-*)` |
| `insets` on a screen | a block pinned into the top or bottom safe area, the content scrolling under it | `.safeAreaInset(edge:)` | `Scaffold` slots | a row above or below the content | sticky regions |
| `measure` | the block's laid-out size readable as `self.size` in its subtree | `.onGeometryChange(for:)` | `onSizeChanged` | `SizeChanged` | `ResizeObserver` |
| `scroll.snap`, `margins`, `position` | snapping by view, content margins, the scrolled-to item bound to state | `.scrollTargetBehavior(.viewAligned)`, `.contentMargins`, `.scrollPosition(id:)` | `SnapFlingBehavior`, `contentPadding`, `LazyListState` | `ScrollViewer` snap points, `Padding`, `BringIntoView` | `scroll-snap`, `scroll-padding`, `IntersectionObserver` |
| `section.pinned` | a section's header (and footer) sticks while its rows scroll | `LazyVStack(pinnedViews:)` | `stickyHeader` | `ListView` group headers | `position: sticky` |
| `split` block | list-detail with an optional inspector; one column below 600 points, where the detail is pushed | `NavigationSplitView`, `.inspector` | `ListDetailPaneScaffold`, the supporting pane | `NavigationView` with a `Frame`, a `SplitView` pane | the shell's sidebar and panes |
| `env.textScale` | the text size as a number, so a document can switch a row to a column at large sizes | `dynamicTypeSize` | `fontScale` | `UISettings.TextScaleFactor` | the root font size |

A custom layout *algorithm* stays out (§ 4): it would be code. `absolute` with `box` and the maths helpers already
covers the planner, the timeline and the radial menu.

**Layout conformance** (Phase 0). `packages/contracts/ui/layout-vectors.json` (planned) holds documents with fixed-size
leaves and the expected frame of every `id` at given widths. Each renderer reports its laid-out frames:
- SwiftUI: from a test host with `onGeometryChange`;
- Compose: from `onGloballyPositioned` in Robolectric;
- WinUI: from `TransformToVisual`;
- the web: from `getBoundingClientRect` in Playwright.

The tolerance is 0.5 point. Text is measured separately (fonts differ by design) with a tolerance on the line count.

### 3.5 The look: text, symbols, materials, effects (revision 6)

| Addition | What | SwiftUI | Compose | WinUI 3 | Web |
|---|---|---|---|---|---|
| `text.spans` | inline runs (the `richtext` inline shape) in one `text`: a bold amount inside a sentence, a link | `Text` + `AttributedString` | `AnnotatedString` | `TextBlock.Inlines` (`Run`, `Bold`, `Hyperlink`) | `<span>`s |
| `design`, `width`, `leading`, `tracking`, `minScale` | rounded, serif, mono; condensed, expanded; line spacing; letter spacing; shrink to fit | `.fontDesign`, `.fontWidth`, `.lineSpacing`, `.tracking`, `.minimumScaleFactor` | `FontFamily`, the `wdth` axis of Google Sans Flex, `lineHeight`, `letterSpacing`, autosize | Segoe UI Variable's axes; `LineHeight`, `CharacterSpacing`; `Viewbox` for shrinking | `font-family`, `font-stretch`, `line-height`, `letter-spacing` |
| the icon set | from 113 names to the full generated set of symbols with a twin on every platform (planned: about 1,100); `icons.json` gains a `fluent` column | SF Symbols | Material Symbols Rounded | Fluent UI System Icons (MIT) | Material Symbols |
| `icon.mode`, `icon.value` | monochrome, hierarchical, palette, multicolour; a variable value 0–1 | `.symbolRenderingMode`, `Image(systemName:variableValue:)` | `FILL` and `GRAD` axes; palette by layering; no multicolour | filled and regular variants; palette by layering | the font's axes |
| `material` fill | `ultraThin`, `thin`, `regular`, `thick`, `glass` | `.background(.regularMaterial)`, `.glassEffect()` (iOS 26) | a translucent tonal surface (`surfaceContainer` at 85 %, Material 3 Expressive's idiom) | Acrylic, Mica (`MicaBackdrop`, `DesktopAcrylicBackdrop`, `AcrylicBrush`) | `backdrop-filter: blur() saturate()` |
| `button.style: glass` | a glass or tonal capsule | `.buttonStyle(.glass)` | `FilledTonalButton` in the expressive shape | `Button` with an Acrylic background | backdrop-filter pill |
| `shadow` object | `{color, radius, x, y}` beside `sm`, `md`, `lg` | `.shadow(color:radius:x:y:)` | `Modifier.shadow` (elevation; coloured from API 28) | `ThemeShadow` / `DropShadow` (Composition) | `box-shadow` |
| `filters` | `blur`, `saturation`, `brightness`, `contrast`, `grayscale`, `hueRotation`, `invert` | the matching modifiers | `RenderEffect` (API 31) and `ColorMatrix` | Composition effects (Win2D) | CSS `filter` |
| `clip`, `mask` | clip to a shape (`circle`, `capsule`, `rounded`, a `path`); mask by a gradient (a fade at a scroll's edge) | `.clipShape`, `.mask` | `Modifier.clip`, `drawWithContent` + `BlendMode.DstIn` | `CompositionGeometricClip`, `CompositionMaskBrush` | `clip-path`, `mask-image` |
| `blend`, `group` | blend modes, a compositing group | `.blendMode`, `.compositingGroup` | `graphicsLayer { compositingStrategy }`, `BlendMode` | `CompositionEffectBrush` blend | `mix-blend-mode`, `isolation` |
| `rotation3d`, `anchor` | rotation around an axis with perspective; the anchor of scale and rotation | `.rotation3DEffect`, `.scaleEffect(anchor:)` | `graphicsLayer { rotationX/Y; transformOrigin }` | `Visual.RotationAxis`, `CenterPoint` | `transform: perspective() rotate3d()`, `transform-origin` |
| `angular`, `mesh` gradients | a conic gradient; a mesh of colours | `AngularGradient`, `MeshGradient` | `Brush.sweepGradient`; mesh drawn with `drawVertices` (🟡) | conic by Win2D; mesh 🟡 | `conic-gradient`; mesh drawn on a canvas (🟡) |
| `effect` (revision 8) | a named effect from a fixed catalog: `shimmer`, `glow`, `ripple`, `noise` | Metal shaders compiled into the app (`ShaderLibrary`) | AGSL compiled into the app (API 33), else a gradient sweep | Composition effects | CSS animation |
| `env.boldText`, `contrast`, `reduceTransparency` | accessibility settings readable by a document | environment values | `isHighTextContrast` | `AccessibilitySettings.HighContrast` | `prefers-contrast`, `prefers-reduced-transparency` |

With `reduceTransparency`, every renderer replaces a `material` with its opaque surface. With increased contrast, the
tokens switch to their high-contrast values.

### 3.6 Motion (revisions 4 and 5)

The heart of compiled fidelity. Today a block's `animate` (`{type, duration, bounce}`) animates its visual properties
when their values change, `set` with `animate` animates the changes it causes, and `transition` is one of four words.
That is SwiftUI's implicit and explicit animation, but nothing more: no shared geometry, no keyframes, no
gesture-driven or scroll-driven values, and on the web no layout animation.

#### 3.6.1 The motion value

Everywhere a property takes a motion: a block's `animate`, `set.animate`, a transition's `animate`, `release`,
`reorder`, a keyframe. It is one of:

| Form | Example | Meaning |
|---|---|---|
| an **intent** | `"smooth"`, `"snappy"`, `"bouncy"`, `"none"` | drawn with **each platform's own motion system**, so it feels native everywhere; not identical across platforms |
| an **exact spring** | `{"type": "spring", "duration": 400, "bounce": 0.2}` | identical everywhere; `duration` ms (the period of the undamped spring), `bounce` 0–1 |
| an **exact curve** | `{"type": "ease" \| "linear", "duration": 250}` or `{"type": "cubic", "curve": [0.2, 0, 0, 1], "duration": 300}` | a cubic Bézier, identical everywhere |
| any of them with timing | `{"type": "spring", "duration": 500, "bounce": 0.3, "delay": 80, "speed": 1, "repeat": {"count": 3, "reverse": true}}` | `delay` ms, `speed` multiplier, `repeat` a count or `"forever"` (only while the block is visible) |

The existing object form keeps its meaning: revision 3's documents animate as before.

**Intents**, per platform:

| Intent | iPhone, Mac | Android | Windows | Web |
|---|---|---|---|---|
| `smooth` (the default where a motion is needed and none is given) | `.smooth` (0.5 s, bounce 0) | `MaterialTheme.motionScheme.defaultSpatialSpec()` for position and size, `defaultEffectsSpec()` for opacity and colour | `SpringScalarNaturalMotionAnimation`, period 0.5 s, damping 1, or Fluent's decelerate curve for opacity | the iPhone's spring, sampled to a CSS `linear()` easing |
| `snappy` | `.snappy` (0.5 s, bounce 0.15) | `fastSpatialSpec()` / `fastEffectsSpec()` | spring, period 0.35 s, damping 0.85 | the iPhone's |
| `bouncy` | `.bouncy` (0.5 s, bounce 0.3) | the expressive scheme's spatial spec (it overshoots) | spring, period 0.5 s, damping 0.7 | the iPhone's |
| `none` | no animation | | | |

**Exact springs everywhere:**
- **SwiftUI:** `.spring(duration:bounce:)`.
- **Compose:** `spring(dampingRatio = 1 - bounce, stiffness = (2π / duration)²)`, mass 1.
- **WinUI:** a natural-motion animation with `Period = duration` and `DampingRatio = 1 - bounce`.
- **The web:** the closed-form solution, sampled into `linear()`, or stepped per frame for an interrupted spring.

`motion` in `vectors.json` (planned) holds sampled positions at given times for each form. The core's sampler and each
platform's own spring must agree within 1 %. Where a platform's spring can't, the renderer drives the property itself
from the core's sampler.

#### 3.6.2 Implicit and explicit animation, completion, layout

- `animate` on a block (implicit) and `set.animate` (explicit) stay. `set` gains `then`: actions run when the
  animation it started settles. The platform hooks are `withAnimation(_:completionCriteria:_:completion:)`, the
  `animateTo` suspend's return, Composition's `ScopedBatch.Completed` and the web's `Animation.finished`.
- **Layout animation is required** of every renderer. Inside an animated transaction (a `set` with `animate`, or a
  block whose `animate` watches what moved it), blocks that change position or size move there with the motion:
  - **SwiftUI:** built in.
  - **Compose:** `Modifier.animateItem` in lazy lists, `animateContentSize` and `LookaheadScope` elsewhere.
  - **WinUI:** an `ImplicitAnimationCollection` on `Offset` and `Size` of each element's `Visual`.
  - **The web:** FLIP (measure, invert, play with the Web Animations API).
- The audit's "FLIP reorder" becomes nothing to write at all.
- `animated` state (revision 4): `"state": {"progress": {"value": 0, "animate": "smooth"}}` declares a number that
  animates toward each new value. Expressions read the in-between values. This is SwiftUI's `Animatable` and Compose's
  `Animatable<Float>`, for a ring that fills or a number in a `path`.

#### 3.6.3 Transitions

`transition` keeps its words (`opacity`, `scale`, `slide`, `none`, where the platform's default is `opacity`) and adds
an object of composable effects:

```json
"transition": {
  "insert": [ { "opacity": 0 }, { "scale": 0.9, "anchor": "top" }, { "offset": { "y": 16 } }, { "blur": 8 } ],
  "remove": [ { "opacity": 0 }, { "move": "bottom" } ],
  "animate": "snappy"
}
```

The effects are `opacity`, `scale` (with `anchor`), `offset`, `move` (from an edge), `blur`, `push` (from an edge,
the old content leaving the other way) and `rotation`. `insert` alone is symmetric.

| | SwiftUI | Compose | WinUI 3 | Web |
|---|---|---|---|---|
| maps to | `.asymmetric(insertion:removal:)` of `.opacity.combined(with: .scale(…, anchor:))`, `.move(edge:)`, `.push(from:)`, `.blurReplace` | `fadeIn() + scaleIn(transformOrigin) + slideIn…` in `AnimatedVisibility` / `AnimatedContent` | `ImplicitAnimationCollection` for `Shown` and `Hidden` on the element's `Visual` | WAAPI keyframes on enter; the leaving element kept in place until its animation ends |

The audit's "blur-in titles" is `"insert": [{"opacity": 0}, {"blur": 8}]`.

#### 3.6.4 Shared geometry and zoom navigation

`match` (revision 4): a block's match id, unique among visible blocks. Two cases:
- **Within a screen.** When one block with an id leaves and another with the same id enters in the same animated
  transaction, the newcomer animates from the old one's frame. Expanding a card into a panel is this.
- **Across screens.** `navigate` takes `transition: {"zoom": "<match id>"}`, and the matched block on the current
  screen becomes the source of the push. A block on the destination with the same `match` is the per-element target.

| | Within a screen | Across screens (push) |
|---|---|---|
| SwiftUI | `matchedGeometryEffect(id:in:)` with one `@Namespace` per screen | the source gets `.matchedTransitionSource(id:in:)`; the destination `.navigationTransition(.zoom(sourceID:in:))` (iOS 18). The whole destination zooms from the source, interactively dismissable by a swipe down. iOS can't fly one element across a navigation push, so per-element targets are ignored there; the zoom is the platform's idiom |
| Compose | `SharedTransitionLayout` + `Modifier.sharedElement(rememberSharedContentState(id), animatedVisibilityScope)`, stable in Compose 1.10. The renderer wraps every `if` and `switch` swap that holds a `match` in `AnimatedContent`, so a scope exists | `sharedBounds` on the source and the destination container (a container transform) plus `sharedElement` for each per-element target; predictive back scrubs it |
| WinUI 3 | no built-in: the renderer animates the newcomer's `Visual` from the old frame (offset and scale keyframes) | `ConnectedAnimationService.PrepareToAnimate` on the source, `TryStart` on the destination's matched element, with coordinated elements for the rest |
| Web | the View Transitions API (`document.startViewTransition`, `view-transition-name` per match id), else FLIP | the same, across the renderer's own screen change |

With Reduce Motion on, both become a crossfade.

#### 3.6.5 Keyframes and phases

`keyframes` (revision 4) on a block: per-property tracks, started by a trigger:

```json
"keyframes": {
  "trigger": "=state.saved",
  "tracks": {
    "scale":    [ { "value": 1.2, "duration": 120, "curve": "easeOut" }, { "value": 1, "animate": "bouncy" } ],
    "rotation": [ { "value": -6, "duration": 60 }, { "value": 6, "duration": 120 }, { "value": 0, "duration": 60 } ]
  }
}
```

The fields:
- `trigger`: any value; the animation plays when it changes. Or `"on": "appear"`, or `"repeat": true` to loop while
  the block is visible.
- Animatable properties: `opacity`, `scale`, `scaleX`, `scaleY`, `offsetX`, `offsetY`, `rotation`, `blur`,
  `brightness`.
- A keyframe is linear by default; `curve` makes it cubic; `animate` with a spring makes it a spring keyframe; `"move":
  true` makes it a jump.
- A phase animation is a list of keyframes with spring steps, so there is one mechanism, not two.

| SwiftUI | Compose | WinUI 3 | Web |
|---|---|---|---|
| `keyframeAnimator(initialValue:trigger:)` with a `KeyframeTrack` per property (`LinearKeyframe`, `CubicKeyframe`, `SpringKeyframe`, `MoveKeyframe`) | an `Animatable` per property driven by `keyframes { }` (springs as segments) | `ScalarKeyFrameAnimation` per property on the `Visual`, `InsertKeyFrame` with easing | `element.animate()` with offsets, springs pre-sampled |

`keyframe` vectors (planned) give sampled values per track.

#### 3.6.6 Content transitions, symbol effects, feedback

These are revision 4.

**`contentTransition` on `text` and `icon`:**
- the values are `numeric` (digits roll), `interpolate` (weights and sizes morph) and `replace` (a glyph swaps with a
  bounce);
- `text.count` stays for counting from one number to another.

| SwiftUI | Compose | WinUI | Web |
|---|---|---|---|
| `.contentTransition(.numericText(value:))`, `.interpolate`, `.symbolEffect(.replace)` | `AnimatedContent` per character with `slideInVertically togetherWith slideOutVertically` | per-digit `TextBlock`s with a translate keyframe | per-digit spans with WAAPI |

**`icon.effect`:**
- `{kind, trigger}` plays once when `trigger` changes; `{kind, active}` plays while `active` is true;
- the kinds are `bounce`, `pulse`, `scale`, `wiggle`, `rotate`, `breathe`, `variableColor` and `appear`/`disappear`.

| SwiftUI | Compose, WinUI, web |
|---|---|
| `.symbolEffect(_:options:value:)` and `(isActive:)`: exact | keyframe approximations from one shared table in the core (scale and rotation tracks), and on Material Symbols the axes (`FILL`, `wght`). Symbol effects count 🟡 on those three platforms |

**`feedback` on a block:**
- `{style, trigger}` plays a haptic when `trigger` changes;
- the styles are `selection`, `success`, `warning`, `error`, `light`, `medium`, `heavy`, `impact`, `alignment`, `levelChange`.

| SwiftUI | Android | Windows, web |
|---|---|---|
| `.sensoryFeedback(_:trigger:)` | `View.performHapticFeedback` (`SEGMENT_TICK`, `CONFIRM`, `REJECT`, `GESTURE_THRESHOLD_ACTIVATE`, …) | nothing |

The `haptic` action stays for a haptic tied to an action.

#### 3.6.7 Gesture-tracked values and release velocity (revision 5)

Today a drag's `change` runs `set` actions every frame, and a block's `offset` reads the state. That is SwiftUI's
`@State` offset pattern, and it works. Two things are missing: state that resets itself, and a release that carries
the finger's velocity into a spring.

```json
"onDrag": {
  "axis": "x", "track": true,
  "release": { "to": { "dx": "=if(event.dx > 120, 400, 0)" }, "animate": "bouncy", "then": { "do": "http", "...": "..." } },
  "end": [ ]
}
```

- **`track: true`** exposes a `gesture` root to the block and its subtree: `{dx, dy, x, y, vx, vy, scale, rotation,
  active}`. It is live while the finger moves. This is SwiftUI's `@GestureState` scoped to a view, and it needs no
  state key, so every item of a `repeat` has its own.
- **`release`:** on `end`, `gesture.dx`/`dy` (and `scale`, `rotation` for pinch and rotate) animate to `release.to`
  (default zero) with `release.animate`, starting at the gesture's velocity. Then `release.then` runs:

  | SwiftUI | Compose | WinUI 3 | Web |
  |---|---|---|---|
  | `withAnimation(.interpolatingSpring(duration:bounce:initialVelocity:))`, the velocity normalised by the distance to go | `Animatable.animateTo(target, spring, initialVelocity = vx)` | `InteractionTracker` with inertia modifiers, or a natural-motion animation with `InitialVelocity` | the core's spring stepped per frame from `vx` |

- **New gestures:** `onDoubleTap`, `onRotate`, `onHover` (with `hover: "lift" | "highlight"`), and `press:
  "scale" | "opacity" | "none"` (the pressed look of a tappable block; Android adds its ripple, Windows its
  pointer-over state). `simultaneous: true` lets a block's drag and pinch run together.
- **Reorder** (`list.reorder`, `repeat.reorder`): `{activation, lift: {scale, shadow}, animate, onMove}` with
  `event.key`, `event.from`, `event.to`. The others glide aside with layout animation, and the helper `move(list, from,
  to)` (revision 5) gives the new order for an optimistic update:
  - **SwiftUI:** `List` + `.onMove` (with `EditButton` in edit mode), a long-press drag in a lazy stack.
  - **Compose:** a long-press drag with `animateItem`.
  - **WinUI:** `ListView.CanReorderItems`.
  - **The web:** pointer capture and FLIP.
- **Drop** (`onDrop`): `{accept: ["image/*", "application/pdf"], action}`. Files dropped on a block go to a
  multipart `http`:
  - SwiftUI: `.dropDestination(for: URL.self)`;
  - Compose: `dragAndDropTarget`;
  - WinUI: `AllowDrop` + `DragOver`/`Drop`;
  - the web: HTML drag and drop.

#### 3.6.8 Drive tables: per-frame values without expressions (revision 5)

Scroll-driven and gesture-driven effects (parallax, a header that shrinks, an icon that grows under a swipe) must run
at 120 Hz on the render path. A per-frame expression evaluation in the UI thread is the wrong tool. A **drive** maps
one input to visual properties with a piecewise table:

```json
"drive": { "from": "scroll", "map": { "opacity": [[-1, 0.4], [0, 1], [1, 0.4]], "scale": [[-1, 0.92], [0, 1], [1, 0.92]] } }
```

- **`from`:**
  - `scroll`: the block's phase in its scroll view, −1 entering, 0 fully in view, 1 leaving; SwiftUI's
    `ScrollTransitionPhase.value`;
  - `scroll.offset`: the nearest scroll view's offset in points, negative when pulled;
  - `gesture.dx`, `gesture.dy`, `gesture.scale`, `gesture.rotation`: a tracked gesture of an ancestor;
  - `progress.<state key>`: an `animated` state value.
- **`map`:**
  - targets the transform and filter properties (`opacity`, `scale`, `scaleX`, `scaleY`, `offsetX`, `offsetY`,
    `rotation`, `blur`, `brightness`);
  - each table has 2–16 points sorted by input and is linear between them, clamped at the ends;
  - an optional `curve` per table eases each segment.
- **Never layout.** A drive doesn't change layout, so nothing re-measures.
- **Cost.** The table is resolved once; each frame is a lookup.

| SwiftUI | Compose | WinUI 3 | Web |
|---|---|---|---|
| `.scrollTransition(.interactive) { c, phase in … }`; `.visualEffect { c, proxy in … }` with `proxy.frame(in: .scrollView)`; gesture inputs through the view's tracked state | `Modifier.graphicsLayer { … }` reading the `LazyListState`, scroll position or `Animatable` **in the draw phase** (no recomposition) | `ExpressionAnimation` on the element's `Visual`, bound to `ElementCompositionPreview.GetScrollViewerManipulationPropertySet` or an `InteractionTracker`: it runs on the compositor, off the UI thread | CSS scroll-driven animations (`animation-timeline: view()` and `scroll()`) where the browser has them, else one `requestAnimationFrame` loop writing `transform` and `filter` |

#### 3.6.9 Reduce Motion

Under the setting (`accessibilityReduceMotion`, the animator duration scale at 0, `UISettings.AnimationsEnabled`,
`prefers-reduced-motion`), renderers apply one rule:
- **Becomes a crossfade:** transitions with movement, scale or blur, and `match` and zoom.
- **Turned off:** keyframes and repeating animations, unless marked `"essential": true` (a progress pulse); drives
  from `scroll`; symbol effects other than `replace`.
- **Stays:** gesture-tracked movement still follows the finger (direct manipulation). The release settles with a
  critically damped spring of 0.2 s.
- **Become 0.2 s ease-outs:** intents.

The document reads the setting as `env.reducedMotion` (today).

### 3.7 Gestures and input (revision 5)

Besides § 3.6.7, revision 5 adds:
- **Focus**: a `focus` action `{to: <field id> | null}`, `onSubmit` and `submitLabel` (`done`, `next`, `search`,
  `send`, `go`) on text fields, and a keyboard bar (toolbar `placement: "keyboard"`). The hooks are `@FocusState`
  and `.focused`, `FocusRequester` and `ImeAction`, `Focus()` and `InputScope`, and `focus()` with `enterkeyhint`.
- **Shortcut alternatives**: `keys` may be a list (`["g i", "mod+shift+i"]`). The first form a platform can take
  wins, so a chord serves the web, Android and Windows, and a single step serves the iPhone and iPad. This closes the
  audit's G9.
- **The web's camera prompt**: when a browser refuses `capture` from `onAppear`, the renderer shows a full-width "Take
  photo" prompt at the top of the screen. The spec tells authors to design the first frame for that tap (the audit's
  G6: a browser rule, now designed rather than silent).
- **Accessibility actions**: `a11y.actions` (`[{label, action}]`) on any block; `a11y.adjust` (`{increment,
  decrement}` actions, for a custom stepper or rating); `a11y.order` (reading priority).

### 3.8 Navigation and presentation (revision 7)

| Addition | What | SwiftUI | Compose | WinUI 3 | Web |
|---|---|---|---|---|---|
| `primaryAction` (document) | the screen's main action, drawn in the platform's idiom; `menu` makes it a menu | a prominent trailing toolbar button (glass on iOS 26) | a `FloatingActionButton`, or `FloatingActionButtonMenu` with `menu`, hiding on scroll | an accent `AppBarButton` in the `CommandBar` | the shell's primary pill; at phone width a floating button over the tab bar |
| toolbar `placement` | `primary`, `secondary` (today), `bottom`, `keyboard`, `principal` | `.toolbar(placement: .bottomBar)`, `.keyboard`, `.principal` | `BottomAppBar` / `HorizontalFloatingToolbar` | `CommandBar` at the bottom, a custom title area | a bottom bar |
| `tabs.minimize`, a tab's `role: "search"` | the tab bar shrinks on scroll; a search tab | `.tabBarMinimizeBehavior(.onScrollDown)`, `Tab(role: .search)` (iOS 26) | `NavigationSuiteScaffold`, a search destination | `NavigationView` with `AutoSuggestBox` | the shell's search place |
| sheet `interaction`, `dismissible`, fraction and height detents | the content behind stays usable; swipe to dismiss locked while a form is dirty | `.presentationBackgroundInteraction`, `.interactiveDismissDisabled`, `.fraction`, `.height` | `ModalBottomSheet` + `SheetState(confirmValueChange)`, a partial `BottomSheetScaffold` | a `ContentDialog`, a right-hand pane or a `Flyout`: Windows has no bottom sheet, and the idiom is the fidelity | the sheet (a dialog from 768 px) |
| `popover` | anchored to a block; a sheet on phones | `.popover(attachmentAnchor:)` | a `Popup` or a menu-like surface; a bottom sheet on phones | `Flyout` anchored to the element | a popover (`popover` attribute) |
| `confirm.style: "sheet"` | the destructive choice from the bottom | `.confirmationDialog` | a bottom sheet of actions | `MenuFlyout` or `ContentDialog` | an action sheet |
| `disclosure` block | an expandable row with children, nested for outlines | `DisclosureGroup`, `OutlineGroup` | an expandable `ListItem` with `AnimatedVisibility` | `Expander`, `TreeView` | `<details>` with motion |
| `buttons` block | a group of related buttons, connected or separate | `ControlGroup` | `ButtonGroup` (Material 3 Expressive) | `SplitButton`, `ToggleSplitButton`, a `StackPanel` of buttons | a button group |
| `carousel` block | cards that snap, peeking or full | a paged `ScrollView` with `.scrollTargetBehavior(.viewAligned)` | `HorizontalMultiBrowseCarousel` | `FlipView` + `PipsPager` | `scroll-snap` |
| `list.selection`, `list.index`, `row.insets`, `separator`, `background` | multi-select with an edit mode; a section index; row styling | `List(selection:)`, `EditButton`, `.sectionIndexLabel` (iOS 26), `.listRowInsets` … | selection state, a fast scroller (🟡) | `ListView.SelectionMode`, `SemanticZoom` (the index's idiom) | checkboxes, an index rail |
| `search.scopes`, `suggestions` | scope tabs under the field; suggested completions and tokens | `.searchScopes`, `.searchSuggestions` | `SearchBar` + `FilterChip`s | `AutoSuggestBox`, a `SelectorBar` | the shell's search popover |
| `menuPreview`; menu items `checked`, sections, three levels | a preview over the context menu; checkmark and toggle items | `.contextMenu(menuItems:preview:)` | a long-press bottom sheet with the preview (🟡) | `MenuFlyout` + `ToggleMenuFlyoutItem` (no preview: 🟡) | a menu with a preview card |
| `back.to` | `"root"` or a screen path: pop several | `NavigationPath` | `popBackStack(route, inclusive)` | `Frame.BackStack` | the renderer's stack |
| deep links (revision 9) | `ownwing://ext/<id>?path=…` and the universal link of the extension's address, opening a screen | `.onOpenURL` | an intent filter | protocol activation | the URL |

### 3.9 State and logic (revision 8)

**`computed`.** Named derived values, declared once and read as `computed.<name>`:

```json
"computed": { "subtotal": "=sum(state.lines, l => l.qty * l.price)", "tax": "=round(computed.subtotal * 0.14975, 2)" }
```

- They are evaluated lazily, memoised on their reads, and re-evaluated only when what they read changes:
  `derivedStateOf` semantics.
- A cycle is refused by the validator. A `computed` may read another.
- This is the answer to "live totals go through a 250 ms server round trip" (the audit's latency note): sums,
  discounts and simple tax lines move to the device, exact by the vectors. The jurisdiction-specific tax rules stay on
  the server.

**`http.optimistic`.** `{source, value}` replaces a source's value at once and keeps the old one:
- on failure, the old value comes back and `catch` runs;
- on success, the source refreshes as usual (the server's truth wins).

**Machines.** Finite state machines as data, for flows the device must run alone: a wizard, a timer, a multi-step
gesture, a game turn.

```json
"machines": {
  "checkout": {
    "initial": "cart",
    "states": {
      "cart":    { "on": { "next": { "target": "address", "if": "=len(data.cart) > 0" } } },
      "address": { "on": { "next": { "target": "pay", "if": "=form.address.valid" }, "back": "cart" },
                   "entry": { "do": "focus", "to": "street" } },
      "pay":     { "on": { "paid": "done", "back": "address" }, "after": { "600000": "cart" } },
      "done":    { "final": true, "entry": { "do": "haptic", "style": "success" } }
    }
  }
}
```

- **Driving it:**
  - the `send` action (`{"do": "send", "machine": "checkout", "event": "next", "data": …}`) drives it;
  - `machine.checkout.state` and `machine.checkout.data` read it;
  - `entry`/`exit` run actions;
  - `after` takes a timeout of at least 100 ms;
  - `if` guards are expressions.
- **What it isn't:** no parallel or nested states, no history, no eventless loops beyond 32 transitions per event.
  That is the subset of SCXML and XState that is a table, not a program.
- **App Review:** these are declarative tables like the state machines in dotLottie and Rive files, which ship in
  App Store apps (Duolingo's Rive characters).

**The line.** The language stays closed. What it never gets:
- user-defined functions;
- recursion;
- loops beyond the list helpers;
- unbounded work: every evaluation has the step budget, every machine its transition cap;
- reflection over the app;
- a way to name a native API.

A document can only *choose among* behaviours the app ships. This is the test § 7.2 draws from the store rules: no
native code, the same purpose, no new capability, no storefront. Arbitrary algorithms stay on the extension's server,
where they belong anyway.

### 3.10 Data (revisions 8 and 9)

- **Patches** (revision 8). An event stream message `event: patch` with `data: {"source": "<name>", "ops": [<RFC 6902
  operations>]}` changes one source's value in place, with no refetch. The core applies it and the renderer animates
  what moved (keys keep identity). It is DivKit's and Netflix's lesson: send what changed, not the page.
- **Prefetch** (revision 8). `prefetch: ["/api/ui/projects/7"]` on a block or the document fetches and caches a screen
  the person is likely to open next. The zoom transition then lands on a drawn screen, not a spinner.
- **The outbox** (revision 9, opted in per action). `http` with `queue: true` and an idempotency key is kept on the
  device when offline and replayed in order on reconnect. The owner chooses which screens may queue (never money or
  identity). This is the audit's offline-writes row, as a choice, not a default.

### 3.11 Animation assets: dotLottie (revision 8)

```json
{ "type": "lottie", "src": "/api/assets/success.lottie", "play": "once", "trigger": "=state.saved",
  "speed": 1, "segment": { "marker": "check" }, "theme": { "accent": "accent" },
  "stateMachine": { "id": "toggle", "inputs": { "on": "=state.enabled" }, "events": { "done": { "do": "set", "state": "x", "value": 1 } } },
  "progress": "=gesture.dx / 200", "a11y": { "label": "Saved" } }
```

The properties:
- `play`: `auto`, `once`, `loop` or `never`, with `progress` driving it.
- `segment`: frames or a marker.
- `theme`: the file's slots bound to tokens, so the animation follows light, dark and the extension's accent.
- `stateMachine`: the file's own machine, whose inputs are bound to expressions and whose custom events run actions.
- `progress`: scrubbing, from a drive or a gesture.

**Runtimes:**
- **iPhone and Mac:** `dotlottie-ios` (SwiftUI).
- **Android:** `dotlottie-android` (Compose).
- **Windows:** `dotlottie-rs`'s C API (native Windows x64 and ARM64 builds) drawing into a `SwapChainPanel`, or
  `AnimatedVisualPlayer` with Lottie-Windows.
- **The web:** `dotlottie-web` (WebAssembly).

All but Lottie-Windows share one Rust and ThorVG core, so the four draw the same frames.

**Rules:**
- **Expressions are switched off** in every runtime (dotLottie's theme rules can carry After Effects expressions,
  and `dotlottie-rs` enables them by default: OwnWing builds it without them);
- files are at most **2 MiB**, fetched from the extension's paths like an image, cached like one, with images
  embedded only;
- at most 4 play at once per screen; off screen they pause;
- with Reduce Motion they show their last frame, or `reducedFrame`.

**Why dotLottie and not Rive.** It is an open format (the Lottie specification, with state machines in dotLottie
2.0), every runtime is MIT, and any Lottie tool authors it. Rive's runtimes are MIT and its state machines and data
binding are richer, but:
- its editor is proprietary and paid;
- its Windows runtime is the C++ one (the C# packages are experimental and community-maintained);
- its files can now carry scripts (AnimaScript, Luau), which a no-scripting build must strip.

Rive could come later as a second asset block if the owner wants its data binding (§ 10, D4).

### 3.12 Platform branches

**Semantic first.** Most of the vocabulary says *what*, and each renderer chooses *how* in its platform's idiom:
- `primaryAction`;
- `confirm` with `role: destructive`;
- a `sheet`;
- `material`;
- the intents.

That is why one document feels native on four platforms, and why fidelity is measured against each platform's own
compiled code.

**`variants` when a product must differ.** On any block or toolbar item, `variants` holds property sets per platform,
merged over the block's own:
- the keys are `ios`, `macos`, `apple` (both), `android`, `windows` and `web`;
- the most specific key wins;
- `env.platform` stays for expressions.

```json
{ "type": "button", "label": "Scan", "icon": "scan", "action": { "do": "capture", "field": "receipt.photo" },
  "variants": { "web": { "label": "Upload a photo", "icon": "upload" } } }
```

The validator warns when variants cover more than a fifth of a document's blocks: that is a sign the screen wants a
semantic block instead.

**Where the vocabulary stands per platform:**

| Kind | Features |
|---|---|
| **The same everywhere** (one meaning, one look within tolerance) | stacks, grids, `absolute`, `flow`, `fits`, frames, text styles, spans, paths, shapes, gradients, exact springs and curves, keyframes, drive tables, layout animation, `computed`, machines, charts, `table`, `richtext`, `document` |
| **Native idiom** (same meaning, each platform's look and motion: this *is* the fidelity) | intents, sheets (a dialog on Windows), `primaryAction`, toolbars, tabs (a navigation view on Windows), `popover`, `confirm`, swipe actions (a context menu with a pointer), materials and glass (Mica and Acrylic, tonal surfaces, backdrop blur), zoom navigation (zoom on iOS, container transform on Android, connected animation on Windows, view transition on the web), pickers, menus, focus, step-up |
| **Approximated** (🟡 on that platform) | symbol effects and rendering modes off Apple; mesh gradients off Apple; menu previews off Apple; shared geometry within a screen on Windows; haptics only on phones |

### 3.13 Extensibility: how a new primitive reaches every renderer

**The chain**, kept in one change per block (`tools/agent/trees/ui.md`, Common changes, grows by the core and Windows
steps):
1. the spec (`packages/contracts/ui/README.md`) with the block's row: default, SwiftUI, Compose, WinUI, web;
2. `packages/contracts/ui/schema.py`, which tags each block and property with the revision that added it (planned)
   and generates `schema.json`, the TypeScript types and the core's Rust types;
3. the TypeScript runtime and validator, then the core;
4. vectors for any rule that computes;
5. a twin screen if it draws something new;
6. the four renderers;
7. an example;
8. `tools/agent/parity.md` rows, with a Windows column.

**The test before adding one.** A new block must serve at least two extensions, or be a platform idiom every app
expects. Otherwise the extension uses primitives, or a native island (§ 4). Lessons from the industry:
- DoorDash's untyped `custom` field became the thing new engineers reached for first, which the island's typed
  manifest entry avoids;
- Judo stalled because each feature needed an app update, which is why the vocabulary must be broad *before*
  extensions need it.

### 3.14 Versioning and capability negotiation (Phase 0)

- **The renderer says what it knows.** Every request carries `X-OwnWing-UI-Revision: <n>`, beside the existing
  `X-OwnWing-UI: 1` and `X-OwnWing-Platform` (which gains `windows` and `macos`).
- **The document says what it needs.** `requires: <n>`.
- **The SDK lowers.** `serve()` (TypeScript) and `ownwing::ui::serve` (Rust) lower a document for an older renderer
  before sending it:
  - a block newer than the renderer becomes its `fallback`;
  - an unknown motion property is dropped, because an animation that doesn't run is a graceful loss;
  - an unknown field kind becomes its `fallback`.

  Authors write one document; the server answers each app with what it can draw.
- **The renderer refuses what it can't draw.** A renderer older than `requires` after lowering shows OwnWing's
  "Update the app to open this" screen, not a screen full of placeholders. The validator makes a `fallback` mandatory
  on any block from a revision above the document's `requires`.
- **The support window.** Renderers of the last three revisions are lowered for. Older apps get the update screen.
  Self-built apps update with the stack (`./ownwing update` rebuilds the iPhone app on a Mac).
- **Conformance at every level:**
  - `vectors.json` (expressions, durations, timers, fills, maths, parsing, shortcuts) gains motion, keyframe, drive
    and machine sections;
  - `layout-vectors.json` (planned) holds frames;
  - the twin suite holds pixels, motion, accessibility and cost.

  The core passes all of them once, and the TypeScript runtime passes the same.

### 3.15 Security and sandbox limits

What a document can never do, checked by the validator and again by every renderer:
- run code: no scripting language, no WebAssembly, no shader source, no Lottie expressions, no layout algorithm;
- reach another host: paths only, as today;
- name a native API: only the actions in the spec, each designed, reviewed and permission-gated by the app;
- read another extension's data or state: each extension's runtime is its own (state, cache and persisted values are
  per person and extension);
- outrun its budgets.

The limits this design adds to § 15 of the spec are in appendix B. Native islands (§ 4) are compiled into the app by
whoever builds it, from source in their checkout: an island isn't downloaded either.

### 3.16 Performance budgets

Measured by F5 on reference devices: an iPhone 15, a Pixel 8, a Windows laptop with integrated graphics, Chrome on the
same laptop.

| What | Budget |
|---|---|
| A cached screen's first frame after a tap | ≤ 100 ms (the document and sources from the cache; then a quiet refresh) |
| Decoding and the first layout of a 200-block document | ≤ 16 ms |
| The core's work for one `set` on a drag (dependents, delta) | ≤ 0.5 ms; with drive tables, nothing per frame |
| Renderer work per frame during a drag or scroll at 120 Hz | ≤ 2 ms (of 8.3) |
| Hitch ratio over the twin suite's scripts | ≤ 5 ms/s |
| Memory over the hand-written twin | ≤ 30 MB |
| `ui-core` in the app | ≤ 4 MB per architecture with ICU4X data filtered to OwnWing's 54 languages |
| Expression evaluation per frame, all of a screen | ≤ 1 ms, else the existing 100 ms per-frame stop |

### 3.17 The Windows renderer: WinUI 3

Today the Windows app is a Rust tray icon on the Cloud Files API (clients/desktop/windows), cross-compiled in Docker.
This plan makes it **one OwnWing app for Windows**:
- a WinUI 3 window with the hub, the core modules (Files first, then the rest as the iPhone has them) and the adaptive
  renderer;
- the tray and the sync engine (clients/desktop/engine) inside the same app.

The tray-only binary goes when the window ships (no legacy).

**Why WinUI 3.**
- It is Microsoft's current native toolkit: Windows App SDK 2.7.0 stable (2026-11-17), WinUI developed on GitHub
  since August 2026, Windows 10 1809 and later.
- It draws Fluent's real controls: `NavigationView`, `CommandBar`, `ContentDialog`, `Flyout`, `ListView`, `TabView`,
  `InfoBar`, Mica and Acrylic.
- Its Composition layer has what this design's motion needs, running on the compositor:
  - natural-motion springs (`DampingRatio`, `Period`, `InitialVelocity`);
  - keyframe animations;
  - implicit show and hide animations;
  - `ConnectedAnimationService` for shared elements;
  - `ExpressionAnimation` bound to a scroll viewer's manipulation property set;
  - `InteractionTracker` for gesture-driven motion with inertia (touch, touchpad and pen; a mouse drag goes through
    pointer events);
  - `ItemsRepeater`'s collection transitions.
- Of the cross-platform frameworks only .NET MAUI and Uno's Windows target draw real WinUI controls. Compose
  Multiplatform, Flutter and Avalonia draw their own with Skia. React Native Windows draws its core components with
  Composition, not XAML controls (§ 7.4).

**Two ways to write it** (§ 10, D3):

| | W1: C# on WinUI 3 (recommended) | W2: Rust on `windows-reactor` |
|---|---|---|
| What | a C# renderer that builds WinUI controls in code (a renderer has no XAML markup of its own), Composition for motion, the core through `uniffi-bindgen-cs` (pinned to its UniFFI version) or a C ABI with `[LibraryImport]`; Native AOT (supported since Windows App SDK 1.6: about half the start time) | Microsoft's declarative Rust layer over WinUI 3 controls (in windows-rs since 2026-05, typed builders for 60+ controls, `windows-composition` for Composition, a retained graph since 2026-10) calling the core directly, no FFI |
| For | the supported, documented path; every WinUI control and Composition API; the largest pool of examples; Microsoft's own C# Reactor (preview) shows the same diffing approach | one language with the core and the sync engine; likely to keep building in Docker from Linux like today's tray app; a single small binary |
| Against | the XAML compiler and packaging tools are Windows-only, so builds and tests run on a Windows runner (`windows-latest`, `windows-11-arm`) or a Windows machine, not in the Linux Docker of `checks.sh`; a third-party binding generator at 0.x | **preview**: its API changes each release, panics are fatal, few examples, no large app ships on it yet |
| Verdict | build on this | a one-week spike in Phase 0; revisit at Phase 4 if it stabilises |

**Mapping, by area** (the per-platform rows of § 3.4–3.8):
- **Navigation.** `navigate` push is a `Frame` with `ConnectedAnimation` for `zoom`. `tabs` is a `NavigationView`
  (left or top) or a `SelectorBar`. `split` is a `NavigationView` with a content `Frame` and an inspector pane.
- **Presentation.** A `sheet` is a `ContentDialog` (small detents) or a right-hand pane (large); a `popover` is a
  `Flyout`; a `toast` is an `InfoBar` in the window's notification area; the accessory sits in the footer of the
  `NavigationView`.
- **Lists.**
  - `list` is a `ListView` in OwnWing's grouped style, with its group headers sticky;
  - `swipe` is a `SwipeControl` on touch and the context menu with a mouse (Microsoft's own guidance);
  - `onRefresh` is a `RefreshContainer` on touch and a refresh button in the `CommandBar`;
  - `reorder` is `CanReorderItems`;
  - `list.index` is `SemanticZoom`.
- **Forms.** `form` is a `StackPanel` of labelled controls (`TextBox`, `PasswordBox`, `NumberBox`, `ToggleSwitch`,
  `ComboBox`, `CalendarDatePicker`, `ColorPicker`, `AutoSuggestBox` for searchable pickers).
- **Charts.** Win2D drawing, until the experimental `Chart` control of Windows App SDK 2.5.4 is stable and fits.
- **Maps.** No native map without a web view; MapLibre Native has no WinUI binding, so a tiled image view. 🟡
- **Step-up.** Windows Hello (`UserConsentVerifier`) proving the person to OwnWing like the phones' keystore keys.
- **Icons.** Fluent UI System Icons (MIT, about 2,900 names, regular and filled) as a font through `FontIcon`.
  `icons.json` gains the Fluent name for each icon.
- **Accessibility.** UI Automation peers: `a11y.actions` becomes `IInvokeProvider` children plus the context menu,
  `a11y.adjust` becomes `IRangeValueProvider`, and Narrator reads the tree.

**What Windows lacks** (the idiom swaps that count ✅, and the 🟡 of § 2.3):
- **Idiom swaps:** no bottom sheet (a dialog or pane), no large collapsing title (a page header), no swipe or pull
  with a mouse (menus and buttons).
- **🟡:** no `matchedGeometryEffect` within one page (the renderer animates the frames itself), no haptics.

### 3.18 The Mac

The Mac gets the adaptive renderer by building OwnWingCore's `UIFeature` for macOS. It lives in the Mac app, which
is built from the iPhone's code (`clients/ios`, target `OwnWingMac`, decision 0018). SwiftUI is the same
toolkit, so most of the renderer is shared. The Mac differs in:
- menus in the menu bar;
- `.popover` and `.inspector` as first-class;
- hover and pointer;
- `NavigationSplitView` by default;
- windows instead of sheets for large forms;
- `.keyboardShortcut` chords as single steps;
- no haptics.

`X-OwnWing-Platform: macos` lets `variants.macos` and `variants.apple` aim at it. The Mac counts as the iPhone's column
in the checklist.

### 3.19 The web

The web renderer (`packages/sdk/react`) stays the fourth first-class renderer:
- **Who uses it.** Every extension without its own web app (Links, every generated one) and the preview
  (`./ownwing ext preview`).
- **Its runtime.** It runs on the TypeScript runtime, the reference implementation, held equal to the core by the
  vectors.
- **This design asks of it:**
  - FLIP layout animation for every animated transaction;
  - the View Transitions API for `match` and zoom (crossfade where the browser lacks it);
  - CSS scroll-driven animations for drive tables, with a `requestAnimationFrame` fallback;
  - springs sampled into `linear()` easings, or stepped per frame when interrupted;
  - `backdrop-filter` materials;
  - the `popover` attribute;
  - `dotlottie-web`;
  - pointer-capture gestures with velocity from the last 100 ms of samples.
- **What it can't do** (§ 2.3: 89 % after the plan): haptics, widgets, intents, system search, symbol effects as
  Apple's, a camera opened without a tap.
- **Extensions with their own web app.** They keep it, as the owner decided on 2026-12-06. Their documents still
  serve the native apps, and the web renderer stays available beside it, for instance in the preview, for checking a
  screen.

## 4. What stays out of reach, and the escape hatch

### 4.1 Out of reach without compiled code

| Need | Why data can't | What to use |
|---|---|---|
| A layout algorithm of the extension's own | an algorithm is code | `absolute` + `box` + maths helpers, or an island |
| Its own fonts | OwnWing's look is the platform's fonts | — (by design) |
| Device APIs: Bluetooth, NFC, HealthKit, HomeKit, ARKit, CallKit, a custom camera UI, background location, sensors | each needs a compiled API, a permission sentence and often an entitlement; exposing them to documents is what 4.7.2 forbids | a native island or module |
| Background work, picture in picture, background audio | lifecycle the app must own | a native module |
| High-rate rendering from a non-UI stream: a terminal, a remote screen, a video timeline, a game, 3D, Metal | per-frame drawing from a socket, not from state | a native island |
| Custom rotors (iOS) | no twin elsewhere | headings and links rotors come free from `a11y.role` |
| A third-party SDK's binary (a payment sheet, a map SDK, an ML model) | a binary is code | a native module, if the owner accepts the dependency |
| App extensions: a share extension, a keyboard, a notification content extension | they are separate binaries | the core app may grow generic ones; an extension can't add its own |

### 4.2 The escape hatch: native islands (revision 8)

A **native island** is one compiled view, shipped in an extension's own native package and placed in an adaptive
screen as a block:

```json
{ "type": "native", "view": "terminal", "props": { "session": "=state.session", "fontSize": 13 },
  "height": "fill", "fallback": { "type": "empty", "title": "Open this on the web", "button": { "label": "Open", "action": { "do": "open", "url": "=env.app.url" } } } }
```

How an island is wired:
- **Where it comes from.** An extension's compiled module registers its views by name:
  - an `OwnWingModule`'s `nativeViews` (planned) in Swift;
  - the Kotlin module's in Android;
  - the C# module's on Windows.
- **On the web.** The renderer, served from the extension's own origin, may load the extension's own ES module
  (`/ui/native/<view>.js`, same origin, under the page's CSP).
- **Its interface with the screen.**
  - The renderer passes it `props` (evaluated, so state drives it) and an `emit(event, data)` that runs the block's
    `on: {event: actions}`.
  - It reaches the network only through the module's own signed-in client.
- **Where it isn't compiled in** (a build without that module, or an older app), the block draws its `fallback`.

The rest of the screen stays data: the toolbar, the sheets, the list of sessions, the settings. A terminal becomes one
island inside an adaptive screen instead of a whole compiled module.

**Criteria for an island or a module** (the reviewer checks them when the extension is listed in Community apps):
1. The need is in § 4.1's table. If it could be built from blocks, primitives, drives and machines, it must be.
2. It is open source and compiled from the person's own checkout (as compiled modules are today: Apple allows no
   loading at run time, and nothing is downloaded).
3. It has a `fallback` that keeps the screen useful.
4. It asks the app for capabilities through the manifest's `usage` sentences, never by private means.
5. The **promotion rule**: when two extensions need the same island, it becomes a block in the spec, and the islands
   go.

A whole compiled module (today's `ios` in a manifest) stays for the app that is all island (a remote desktop client).
It wins over `ui` on that platform, as now.

## 5. The worked example

A screen people would judge as "made in SwiftUI". It shows a project list:
- cards reorder with a long-press drag, the others gliding aside;
- a horizontal swipe pins a card, with a spring that keeps the finger's velocity, an icon growing under it, and a
  haptic at the threshold;
- tapping a card zooms into its detail.

The detail has:
- a stretchy, parallax cover image;
- a total that rolls when the range changes and pulses once;
- a bar chart that grows in on appear, animates between ranges, and shows the picked day.

It uses revisions 4–8; `requires: 8`.

### 5.1 The list, `GET /api/ui/projects`

```json
{
  "version": 1,
  "requires": 8,
  "title": "Projects",
  "largeTitle": true,
  "data": { "projects": { "url": "/api/projects", "select": "items", "on": ["projects"] } },
  "events": { "url": "/api/ui/events" },
  "primaryAction": {
    "label": "New project", "icon": "add",
    "action": { "do": "navigate", "to": "/api/ui/projects/new", "present": "sheet" }
  },
  "styles": {
    "card": { "padding": "md", "background": "surface", "cornerRadius": "card", "shadow": "sm" }
  },
  "body": {
    "type": "scroll", "lazy": true, "spacing": "md", "padding": { "horizontal": "lg", "vertical": "md" },
    "children": [{
      "type": "repeat", "items": "=data.projects", "key": "=p.id", "as": "p",
      "reorder": {
        "activation": "longPress",
        "lift": { "scale": 1.03, "shadow": "lg" },
        "animate": "snappy",
        "onMove": {
          "do": "http", "path": "/api/projects/order", "body": { "id": "=event.key", "to": "=event.to" },
          "optimistic": { "source": "projects", "value": "=move(data.projects, event.from, event.to)" }
        }
      },
      "template": {
        "type": "zstack", "align": "start",
        "onDrag": {
          "axis": "x", "track": true,
          "release": { "to": { "dx": 0 }, "animate": "bouncy" },
          "end": {
            "do": "http", "if": "=event.dx > 120 or event.vx > 900",
            "path": "='/api/projects/' + p.id + '/pin'", "body": { "pinned": "=not p.pinned" },
            "optimistic": { "source": "projects", "value": "=map(data.projects, x => if(x.id == p.id, set(x, 'pinned', not x.pinned), x))" }
          }
        },
        "feedback": { "style": "selection", "trigger": "=gesture.dx > 120" },
        "a11y": { "actions": [{ "label": "=if(p.pinned, 'Unpin', 'Pin')", "action": { "do": "http", "path": "='/api/projects/' + p.id + '/pin'", "body": { "pinned": "=not p.pinned" } } }] },
        "children": [
          { "type": "icon", "name": "pin", "color": "orange", "size": 22,
            "padding": { "start": "xl" }, "alignSelf": "center", "a11y": { "hidden": true },
            "drive": { "from": "gesture.dx", "map": { "scale": [[0, 0.5], [120, 1.15]], "opacity": [[0, 0], [60, 1]] } },
            "effect": { "kind": "bounce", "trigger": "=gesture.dx > 120" } },
          { "type": "hstack", "use": ["card"], "spacing": "md", "match": "='card-' + p.id",
            "offset": { "x": "=gesture.dx" },
            "onTap": { "do": "navigate", "to": "='/api/ui/projects/' + p.id", "transition": { "zoom": "='card-' + p.id" } },
            "children": [
              { "type": "image", "src": "=p.thumb", "alt": "=p.name", "width": 56, "height": 56,
                "cornerRadius": "small", "clip": true, "match": "='cover-' + p.id" },
              { "type": "vstack", "spacing": "xxs", "grow": 1, "children": [
                { "type": "text", "text": "=p.name", "style": "headline", "lines": 1 },
                { "type": "text", "text": "=formatNumber(p.hours, {maxDecimals: 1}) + ' h this week'",
                  "style": "subheadline", "color": "ink2", "contentTransition": "numeric", "animate": "snappy" }
              ] },
              { "type": "chart", "kind": "line", "compact": true, "width": 72, "height": 32,
                "data": "=p.week", "x": "=item.day", "y": "=item.hours", "colors": ["accent"],
                "animate": "smooth", "a11y": { "label": "=p.name + ', hours per day this week'" } }
            ] }
        ]
      }
    }]
  }
}
```

### 5.2 The detail, `GET /api/ui/projects/<id>`

```json
{
  "version": 1,
  "requires": 8,
  "title": "=data.project.name ?? ''",
  "state": { "range": "week", "picked": null },
  "computed": {
    "total": "=sum(data.stats.days ?? [], d => d.hours)",
    "pickedDay": "=find(data.stats.days ?? [], d => d.day == state.picked)"
  },
  "data": {
    "project": { "url": "='/api/projects/' + params.id" },
    "stats": { "url": "='/api/projects/' + params.id + '/stats?range=' + state.range" }
  },
  "body": {
    "type": "scroll", "children": [
      { "type": "image", "src": "=data.project.cover", "alt": "=data.project.name", "height": 280, "width": "fill",
        "fit": "fill", "clip": true, "match": "='cover-' + params.id", "safeArea": "ignoreTop",
        "drive": { "from": "scroll.offset", "map": { "scale": [[-200, 1.7], [0, 1]], "offsetY": [[0, 0], [280, 140]] } } },
      { "type": "vstack", "spacing": "lg", "padding": "lg", "children": [
        { "type": "text", "text": "=formatNumber(computed.total, {maxDecimals: 1}) + ' h'", "style": "largeTitle",
          "design": "rounded", "contentTransition": "numeric", "animate": "snappy",
          "keyframes": { "trigger": "=state.range", "tracks": {
            "scale": [ { "value": 1.06, "duration": 120, "curve": "easeOut" }, { "value": 1, "animate": "bouncy" } ] } } },
        { "type": "segmented", "bind": "range", "options": [
          { "value": "week", "label": "Week" }, { "value": "month", "label": "Month" }, { "value": "year", "label": "Year" } ] },
        { "type": "chart", "kind": "bar", "height": 220, "data": "=data.stats.days ?? []",
          "x": "=item.day", "y": "=item.hours", "xType": "date", "colors": ["accent"],
          "animate": "smooth",
          "appear": { "from": "baseline", "stagger": 30, "animate": "bouncy" },
          "select": { "bind": "picked", "axis": "x" },
          "rules": [ { "y": "=data.stats.goal", "label": "Goal", "color": "ink3", "dash": [4, 4] } ],
          "transition": { "insert": [ { "opacity": 0 }, { "offset": { "y": 12 } } ], "animate": "smooth" },
          "a11y": { "label": "Hours per day" } },
        { "type": "text", "if": "=computed.pickedDay",
          "text": "=formatDate(computed.pickedDay.day, 'weekdayDay') + ': ' + formatNumber(computed.pickedDay.hours, {maxDecimals: 1}) + ' h'",
          "style": "subheadline", "color": "ink2",
          "transition": { "insert": [ { "opacity": 0 }, { "blur": 6 } ], "remove": [ { "opacity": 0 } ], "animate": "snappy" } }
      ] }
    ]
  }
}
```

### 5.3 How each renderer draws it

| Piece of the document | iPhone (SwiftUI) | Android (Compose) | Windows (WinUI 3) | Web (React) |
|---|---|---|---|---|
| `scroll` `lazy` + `repeat` keyed by `p.id` | `ScrollView { LazyVStack { ForEach(id:) } }`; each card one `@Observable` node, deltas from the core | `LazyColumn { items(key = id) }`, node properties as `mutableStateOf` | `ItemsRepeater` in a `ScrollView`, one control per key, recycled | a virtualised column keyed by id |
| `primaryAction` | a prominent glass `ToolbarItem(placement: .primaryAction)` | a `MediumFloatingActionButton` that shrinks on scroll | an accent `AppBarButton` in the `CommandBar` | the shell's primary pill (a floating button at phone width) |
| `use: ["card"]` | resolved by the core: padding, `surface`, the `card` radius drawn `.continuous`, a small shadow | the same values; radius as `RoundedCornerShape`, elevation for `sm` | `Border` with `CornerRadius`, `ThemeShadow` | CSS |
| `reorder` (long press, `lift`, `snappy`, `onMove`) | `LongPressGesture().sequenced(before: DragGesture())`; the lifted card `.scaleEffect(1.03).shadow(lg).zIndex(1)`; the others get their new slot inside `withAnimation(.snappy)` (layout animation); on drop the core applies `optimistic` (`move(...)`) and sends the `http`; a failure animates back | `detectDragGesturesAfterLongPress`; the lifted card's `graphicsLayer { scaleX = scaleY = 1.03 }` with `shadowElevation`; `Modifier.animateItem(placementSpec = fastSpatialSpec())` for the others | the repeater's items are reordered with an `ImplicitAnimationCollection` on `Offset` (`ListView.CanReorderItems` where the block is a `list`); the lift is a `Scale` spring on the `Visual` | pointer capture after 500 ms; FLIP for the siblings with the spring as a `linear()` easing |
| `onDrag` `track` on the `zstack`, `offset.x = gesture.dx` | a `DragGesture` writing the node's tracked `gesture` (`dx`, `vx`); `.offset(x:)` reads it; on end `withAnimation(.interpolatingSpring(.bouncy, initialVelocity: vx / distance))` back to 0 | `Animatable(0f)` + `detectHorizontalDragGestures` + `VelocityTracker`; `animateTo(0f, motionScheme's spatial spec, initialVelocity = vx)` | pointer events update `Translation`; on release a `SpringScalarNaturalMotionAnimation` (`Period` 0.5 s, `DampingRatio` 0.7, `InitialVelocity`) on `Translation.X`; on touch an `InteractionTracker` with a rail on X | pointer events write `transform: translateX`; on release the core's spring stepped per frame from `vx` |
| `end` `http` when `dx > 120 or vx > 900`, with `optimistic` | runs after the release starts (not after it settles: `release.then` is for that); the pin flips at once, the server confirms | the same (the core runs actions) | the same | the same (the TypeScript runtime) |
| `drive` from `gesture.dx` on the pin icon | `.visualEffect { c, _ in c.scaleEffect(table(dx)).opacity(table2(dx)) }` reading the tracked value: no body re-evaluation for the icon | `Modifier.graphicsLayer { scaleX = …; alpha = … }` reading the `Animatable` in the draw phase | an `ExpressionAnimation` on the icon's `Visual` referencing the card's `Translation` (`lerp` segments built from the table): runs on the compositor | the table applied in the same frame callback as the card's transform |
| `feedback` when `gesture.dx > 120` changes | `.sensoryFeedback(.selection, trigger:)` | `performHapticFeedback(SEGMENT_TICK)` | nothing | nothing |
| `effect: bounce` on the icon | `.symbolEffect(.bounce, value:)` | a scale keyframe track (1 → 1.2 → 1) from the core's shared table | a `ScalarKeyFrameAnimation` on `Scale` | WAAPI keyframes |
| `onTap` → `navigate` with `transition: {zoom: "card-7"}`, `match` on the card | the card carries `.matchedTransitionSource(id: "card-7", in: ns)`; the pushed screen `.navigationTransition(.zoom(sourceID: "card-7", in: ns))`; a swipe down or the edge swipe dismisses it interactively back into the card | `SharedTransitionLayout` around the `NavHost`; the card `sharedBounds(rememberSharedContentState("card-7"))`; the detail's container the same key (a container transform); predictive back scrubs it | `ConnectedAnimationService.PrepareToAnimate("card-7", card)` before `Frame.Navigate`; on the detail, `TryStart(heroContainer, [coordinated elements])` | `document.startViewTransition` with `view-transition-name: card-7` on the card and the detail's container |
| `match: "cover-7"` on the thumbnail and the cover | ignored across the push (the zoom moves the whole screen: the platform's idiom) | `sharedElement(rememberSharedContentState("cover-7"))`: the image flies from 56 pt to the full-width cover inside the container transform | a coordinated element of the connected animation | a second `view-transition-name` (`cover-7`) |
| `contentTransition: numeric` + `animate: snappy` on the hours | `.contentTransition(.numericText(value:))` inside the delta's `withAnimation(.snappy)` | `AnimatedContent` per digit, `slideInVertically togetherWith slideOutVertically` | per-digit `TextBlock`s with a `Translation` keyframe | per-digit spans with WAAPI |
| compact `chart` with `animate` | Swift Charts `LineMark`, `.animation(.smooth, value: data)` | a `Canvas` path whose points animate through an `Animatable` per point (keyed by `x`) | Win2D path on a `CanvasControl`, points tweened by the core's sampler | SVG path tweened |
| detail cover: `safeArea: ignoreTop`, `drive` from `scroll.offset` | `.ignoresSafeArea(edges: .top)`; `.visualEffect { c, proxy in let y = proxy.frame(in: .scrollView).minY; … }` scaling above 1 when pulled, translating at half speed when scrolled | `graphicsLayer` from `scrollState.value` in the draw phase; `WindowInsets` consumed | `ExpressionAnimation` bound to the `ScrollView`'s `ExpressionAnimationSources` translation: compositor thread | `animation-timeline: scroll()` keyframes generated from the table |
| `computed.total` | evaluated once by the core, re-evaluated when `data.stats` changes | | | the TypeScript runtime |
| `keyframes` on the total (trigger `state.range`) | `.keyframeAnimator(initialValue: 1, trigger: range) { c, s in c.scaleEffect(s) } keyframes: { CubicKeyframe(1.06, duration: 0.12); SpringKeyframe(1, spring: .bouncy) }` | `Animatable` + `keyframes { 1.06f at 120 using FastOutSlowInEasing }` then `animateTo(1f, bouncy spec)` | a `ScalarKeyFrameAnimation` then a spring | WAAPI |
| `segmented` bound to `range` → the `stats` URL changes | `Picker(.segmented)`; the core refetches 250 ms after the change, keeps the old values until the new ones arrive | `SingleChoiceSegmentedButtonRow` | `SelectorBar` or a `RadioButtons` row in segmented style | the segmented pill |
| `chart` bar: `animate`, `appear` (`baseline`, `stagger` 30 ms, `bouncy`), `select`, `rules` | Swift Charts `BarMark` per day; appear by animating each mark's height from 0 with a 30 ms delay per index; between ranges `.animation(.smooth, value: data)` (marks keyed by `x`); `.chartXSelection(value: $picked)` and a `RuleMark` for the picked day and the goal | bars on `Canvas`, an `Animatable` height per key, staggered `LaunchedEffect`s; selection by `pointerInput` with a vertical rule; the goal a dashed line | Win2D bars, heights animated by Composition springs per bar; pointer selection; a dashed goal line | SVG rects, WAAPI with per-index delay; pointer selection |
| picked-day `text` with `transition` (opacity + blur in, opacity out) | `.transition(.asymmetric(insertion: .opacity.combined(with: .blurReplace), removal: .opacity))` | `AnimatedVisibility(enter = fadeIn() + blur via graphicsLayer renderEffect, exit = fadeOut())` | implicit show and hide animations (`Opacity` and a blur effect brush) | WAAPI with `filter: blur()` |
| Reduce Motion on | the zoom becomes a crossfade, the cover's drive and the keyframes stop, the swipe still follows the finger and settles in 0.2 s without bounce, the digits change without rolling | the same rule | the same rule | the same rule |
| VoiceOver, TalkBack, Narrator | each card is one element ("Website redesign, 12 h this week") with the custom action "Pin"; the chart has an audio graph; the reorder is reachable through the drag's accessibility alternative (the card's `menu` gains Move up and Move down, automatically from `reorder`) | `customActions`; `CollectionInfo` | UI Automation `Invoke` children and a context menu; `RangeValue` for the chart's selection | `aria` roles, a hidden table for the chart |

## 6. Alternatives considered

| Approach | What it is | Verdict for OwnWing |
|---|---|---|
| **Three native engines (SwiftUI, Compose, WinUI 3) and the web, on one Rust core** (this design) | data from the server, a compiled renderer per platform, shared logic | **chosen**: real native controls and motion on each platform; the highest effort, which § 8 sizes |
| One engine per platform with no shared core (today's model, plus a fourth port) | Swift, Kotlin, TypeScript and C# runtimes held equal by vectors | rejected: every helper and rule written four times, CLDR differences forever, Windows the most expensive port |
| Compose Multiplatform | one Kotlin UI on Android, iOS, desktop and the web | rejected: it draws its own widgets with Skia on iOS and Windows, so it is not SwiftUI and not WinUI (the owner's bar) |
| Flutter | one Dart UI drawn by its own engine | rejected: custom-drawn everywhere; Shorebird's code push needs an interpreter on iOS and patches only Dart |
| React Native (with or without over-the-air updates) | JavaScript driving native views | rejected: downloaded JavaScript with a native bridge is what 4.7.2 targets for third-party software; React Native Windows draws its core components with Composition, not WinUI controls |
| Lynx (ByteDance, 2025) | JavaScript on two threads, rendering into native views | rejected as the main path: its own element set and look, not SwiftUI, Material or Fluent, and downloaded code |
| Valdi (Snap, 2025) | TypeScript compiled to native views, or run as bytecode | rejected: no over-the-air delivery documented, its own components |
| Redwood + Treehouse (Cash App) | Kotlin Compose driving native widgets, logic updated through Zipline (QuickJS) | rejected: discontinued (final release 0.19.0, 2025-11), and downloaded code |
| Remote Compose (Google, `androidx.compose.remote`) | a binary stream of drawing operations with per-frame expressions, played back | rejected: Android-only, alpha (1.0.0-alpha25, 2026-12), aimed at widgets and Wear |
| LiveView Native (DockYard) | SwiftUI and Compose clients driven over a WebSocket by a server, a Rust core | instructive (its stylesheets for modifiers; its UniFFI core), but its main repository was archived on 2026-02-10 |
| Remote Flutter Widgets, Hyperview, Adaptive Cards | data formats over a host's widget set | the same family as OwnWing's documents: confirms the model, and its limits (rfw: "doesn't let you create widgets"; no logic) |

## 7. Research summary

### 7.1 What the industry does, and what failed

| System | Status (2026-12) | Model | What OwnWing takes |
|---|---|---|---|
| Airbnb Ghost Platform | in use (no public update since 2021) | one GraphQL schema for web, iOS, Android; *sections* (prebuilt components) referenced by id from *screens* with a layout per form factor; typed `IAction`s routed to handlers | one typed schema generating every platform's types (`schema.py` already does it); layouts per size class (`split`, `env.sizeClass`); actions separate from components |
| Lyft (Bikes & Scooters) | in use | protobuf; generic *declarative* components and *semantic* ones the client owns ("an escape hatch": "hard to model complex animations and view hierarchies from the server"); actions as pre-registered client commands | semantic blocks beside primitives (already the two layers); capabilities per client version (`X-OwnWing-UI-Revision`) |
| DoorDash Facets → Mosaic | in use | a `Facet` per view with semantic slots, a fallback category for older apps; client rules (drop a container whose children are all unknown, drop unknown navigation actions) cut their versioning needs by about half; the untyped `custom` field became an anti-pattern | server-side lowering and fallbacks; no untyped escape hatch (islands are named and typed) |
| Shopify remote-ui → Remote DOM | active; all UI extensions moving to Remote DOM with Polaris web components | third-party code in a sandbox (worker, JavaScriptCore) streams DOM mutations to a host that renders allow-listed native components; bundles capped at 64 KB; dated API versions supported 12 months | an allow-list of what can be drawn; dated support windows; but OwnWing avoids the downloaded-code half |
| Spotify HubFramework | archived (phased out) | components and content operations from JSON | a generic framework without a product owner dies; keep the spec owned and tested |
| Netflix CLCS and dynamic pages | in use, scoped to messaging; dynamic pages since 2025 | components, effects and templates over the Hawkins design system; every new component declares a fallback from *baseline* components; typed triggers and actions update a page by inserted sections | baseline fallbacks (the validator's mandatory `fallback` above `requires`); patches rather than refetches |
| Yandex DivKit | very active (33.14.0, 2026-11-30) | JSON cards, typed variables, `@{…}` expressions with pure user functions, triggers, transitions in, change and out keyed by id, animators, patches (partial or transactional), Lottie and other extensions | the closest relative: confirms transitions keyed by id, patches, animators as data, and that pure expressions ship in store apps |
| Nativeblocks | active, small; per its repositories, a Rust core over UniFFI since 2026 [the Rust core is unverified in its docs] | your own native components (`@Block`), actions, versioned frames | the Rust-core direction |
| Judo | dormant | started cross-platform; dropped Android because "the intersection of the SwiftUI/Jetpack Compose Venn diagram just wasn't big enough"; found SDUI "self-defeating" when every feature needed an app update | the vocabulary must be broad before extensions need it; semantic blocks with per-platform idioms answer the Venn problem |
| Microsoft Adaptive Cards | maintained; renders the Windows widgets board and Teams | JSON cards, Host Config styles every element, unknown types dropped, `fallback` and `requires` per element; the Universal Action Model came after hosts diverged | `requires` + `fallback`; one action model from the start (it is) |
| Remote Flutter Widgets | maintained (2.0.0) | widget descriptions, no logic; "doesn't let you create widgets"; avoid it for transitions and drag and drop | a format without motion and gestures can't reach compiled fidelity, hence § 3.6 |
| Hyperview | active | HXML hypermedia over React Native, behaviours (`trigger`, `action`), fragments | partial updates by fragment ≈ patches |
| Cash App Redwood / Treehouse | discontinued ("The decision wasn't technical", 2025-12) | Compose driving native widgets; logic updated by Zipline (QuickJS) | native widgets from a schema work; downloaded logic adds risk without need |
| LiveView Native | archived 2026-02-10 | server-driven SwiftUI and Compose over a WebSocket; a Rust core via UniFFI; modifiers moved to stylesheets because per-view modifiers were slow and broke diffing | canonical modifier order and `styles` (§ 3.3) |
| Google Remote Compose | alpha | drawing operations with per-frame expressions | drive tables are the same idea at a higher level, portable to four toolkits |
| Apple TVML | deprecated in tvOS 18 for SwiftUI | XML templates + JavaScript from a server | Apple's own server-driven UI lost to compiled SwiftUI: the bar is compiled fidelity |

**Lessons:**
1. Ship a closed native vocabulary and send data.
2. Version by capability and degrade predictably, with baseline fallbacks.
3. Keep actions separate from components.
4. Animation and fast local state are where SDUI systems fall short, so they get first-class data here, not an
   escape hatch.
5. Untyped escape hatches spread.
6. One strongly typed schema scales.
7. Send patches, not pages.
8. Generic frameworks die for organisational reasons: OwnWing's spec is a product, with tests (vectors, twins) and an
   owner.

Sources:
- Airbnb: https://medium.com/airbnb-engineering/a-deep-dive-into-airbnbs-server-driven-ui-system-842244c5f5, https://www.infoq.com/news/2021/07/airbnb-server-driven-ui/
- Lyft: https://eng.lyft.com/the-journey-to-server-driven-ui-at-lyft-bikes-and-scooters-c19264a0378e
- DoorDash: https://doordash.engineering/2021/08/24/improving-development-velocity-with-generic-server-driven-ui-components/, https://careersatdoordash.com/blog/part-1-doordash-2025-summer-intern-projects/
- Shopify: https://shopify.engineering/remote-rendering-ui-extensibility, https://github.com/Shopify/remote-dom, https://shopify.engineering/upgrading-checkout-blocks-app-to-polaris-web-components, https://shopify.dev/docs/api/pos-ui-extensions/latest
- Spotify: https://github.com/spotify/HubFramework
- Netflix: https://www.infoq.com/news/2024/07/netflix-server-driven-ui/, https://netflixtechblog.com/unlocking-dynamic-pages-the-evolution-of-netflixs-client-server-graphql-apis-8b4631a59b39
- DivKit: https://github.com/divkit/divkit, https://divkit.tech/docs/en/concepts/expressions.md, https://divkit.tech/docs/en/concepts/animation.md, https://divkit.tech/docs/en/concepts/patches.md
- Nativeblocks: https://nativeblocks.io/docs/get-started/introduction/, https://github.com/nativeblocks/nativeblocks-core-sdk
- Judo: https://www.judo.app/blog/introducing-judo
- Adaptive Cards: https://learn.microsoft.com/en-us/adaptive-cards/rendering-cards/implement-a-renderer, https://adaptivecards.io/explorer/Container.html, https://learn.microsoft.com/en-us/adaptive-cards/authoring-cards/universal-action-model
- Remote Flutter Widgets: https://pub.dev/packages/rfw
- Hyperview: https://github.com/Instawork/hyperview
- Redwood and Zipline: https://github.com/cashapp/redwood, https://github.com/cashapp/redwood/discussions/2894, https://github.com/cashapp/zipline
- LiveView Native: https://github.com/liveview-native/live_view_native, https://dockyard.com/blog/2023/10/24/the-road-toward-live-view-native-v-0-2-part-1
- Remote Compose: https://developer.android.com/jetpack/androidx/releases/compose-remote
- TVML: https://developer.apple.com/documentation/tvml

### 7.2 The store rules, and where data ends and code begins

**Apple App Review Guidelines** (https://developer.apple.com/app-store/review/guidelines/):

- **2.5.2:** "Apps should be self-contained in their bundles, and may not read or write data outside the designated
  container area, nor may they download, install, or execute code which introduces or changes features or
  functionality of the app, including other apps."
- **4.7:** "Apps may offer certain software that is not embedded in the binary, specifically HTML5 and JavaScript mini
  apps and mini games, streaming games, chatbots, and plug-ins." The software must follow 4.7.1–4.7.5:
  - privacy and moderation (4.7.1);
  - **4.7.2** "Your app may not extend or expose native platform APIs or technologies to the software without prior
    permission from Apple";
  - per-instance consent before sharing data or permissions (4.7.3);
  - an index with universal links (4.7.4);
  - age gating (4.7.5).

  The 2025-11-13 update brought HTML5 and JavaScript mini apps into scope, reworded 4.7.2 and added 4.7.5
  (https://developer.apple.com/news/?id=ey6d8onl).

**Apple Developer Program License Agreement § 3.3.1(B)**:
- the text: "Interpreted code may be downloaded to an Application, but only as long as such code: (a) does not change
  the primary purpose of the Application …; (b) does not bypass signing, sandbox or other security features of the OS;
  and (c) for Applications distributed on the App Store, does not create a store or storefront for other
  Applications";
- the source:
  https://developer.apple.com/support/downloads/terms/apple-developer-program/Apple-Developer-Program-License-Agreement-English-UK.pdf
- Apple's Mini Apps Partner Program defines a mini app as code "written in HTML5 or JavaScript, or another language
  approved by Apple" (https://developer.apple.com/programs/mini-apps-partner/).

**Google Play** (https://support.google.com/googleplay/android-developer/answer/9888379):
- "an app may not download executable code (such as dex, JAR, .so files) from a source other than Google Play. This
  restriction does not apply to code that runs in a virtual machine or an interpreter where either provides indirect
  access to Android APIs".

**The line, as this design draws it:**
1. no native code is ever downloaded;
2. the app's purpose doesn't change: extensions are features of a personal cloud the person runs;
3. a document reaches only capabilities compiled into the app, through a closed, typed vocabulary, so nothing is
   *exposed* to it in 4.7.2's sense;
4. there is no storefront in the iPhone app. Community apps (decision 0015) is a website and a CLI that install
   onto the person's own server; installing from inside the apps would need this question asked again.

**Where documents sit in that range.**
- **Safest end.** Declarative documents with a pure expression language (DivKit, Adaptive Cards, Airbnb, Lyft) sit at
  the safest end of the range.
- **Even Turing-complete content has passed review** when it was sandboxed and capability-limited: Rive's Luau,
  Lottie expressions, React Native's JavaScript bundles, Shorebird's interpreted Dart.
- **This design chooses to stay at the safe end:**
  - no scripting;
  - machines as tables;
  - Lottie expressions off.

  App Review could object to machines (§ 3.9) more plausibly than to anything else here. They are optional and come
  in revision 8, after the rest has shipped.
- **Microsoft Store and sideloading.** A sideloaded or self-built Windows app has no store rule. The Microsoft Store's
  policies forbid changing the product's described behaviour by downloaded code; I didn't verify the exact clause for
  this document.

### 7.3 Animation assets

| | Lottie (Airbnb) | dotLottie (`dotlottie-rs`) | Rive |
|---|---|---|---|
| File | JSON or `.lottie` | ZIP: animations, images, state machines, themes, fonts | binary `.riv` |
| Runtime licence | Apache-2.0 | MIT | MIT runtimes; proprietary paid editor |
| Core | per platform (Core Animation, Canvas) | one Rust + ThorVG core everywhere | C++ core + Rive Renderer |
| Interactivity | playback only | declarative state machines (spec 2.0): inputs, guards, pointer events, custom events to the host | state machines and data binding (view models, lists) |
| Theming | value providers in code | slot themes in the file | data binding |
| Embedded code | expressions only on the web player | After Effects expressions, on by default (switched off for OwnWing) | Luau (deprecated) or AnimaScript (WebAssembly); no-scripting builds exist |
| Windows | Lottie-Windows (`AnimatedVisualPlayer`; last release 2024-08) | native Windows x64 and ARM64 builds of the C API | the C++ runtime; the C# packages are experimental and community-run |
| Authoring | After Effects + Bodymovin, Lottie Creator | any Lottie tool, Lottie Creator | Rive's editor only |

Sources: https://dotlottie.io/spec/2.0/, https://github.com/LottieFiles/dotlottie-rs,
https://github.com/LottieFiles/dotlottie-ios, https://github.com/airbnb/lottie/blob/master/supported-features.md,
https://rive.app/docs/runtimes/getting-started, https://rive.app/docs/scripting/security,
https://rive.app/docs/account-admin/pricing.md, https://github.com/CommunityToolkit/Lottie-Windows.

**Native motion APIs this design maps to:**
- **SwiftUI** (iOS 26 is the app's floor, so all of these are available):
  - `spring(duration:bounce:)` and the `.smooth`/`.snappy`/`.bouncy` presets;
  - `keyframeAnimator` and `phaseAnimator` (iOS 17);
  - `matchedGeometryEffect` (14);
  - `navigationTransition(.zoom)` (18);
  - `symbolEffect` (17; `.drawOn` 26);
  - `contentTransition(.numericText)` (16, with a value 17);
  - `scrollTransition` and `visualEffect` (17);
  - `sensoryFeedback` (17);
  - `glassEffect` (26).
- **Compose:**
  - `SharedTransitionLayout`, stable in animation 1.10.0 (2025-12-03; the app's BOM 2026.12.00 has 1.13);
  - `AnimatedContent` (1.5);
  - `keyframes`;
  - Material 3's `MotionScheme`;
  - predictive back in Navigation Compose.
- **Sources:** https://developer.android.com/jetpack/androidx/releases/compose-animation,
  https://developer.android.com/develop/ui/compose/system/predictive-back-setup, Apple's SwiftUI documentation.

### 7.4 Windows, WinUI 3 and a shared Rust core

- **WinUI 3 is active.**
  - Windows App SDK 2.7.0, 2026-11-17 (https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/downloads).
  - 2.0 is the current major, serviced to 2027-04-29
    (https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/release-channels).
  - WinUI is open-sourced in phases, development moved to GitHub in August 2026
    (https://github.com/microsoft/microsoft-ui-xaml/discussions/10700).
  - Windows 10 1809 and later.
  - Native AOT since 1.6 (https://blogs.windows.com/windowsdeveloper/2024/09/04/whats-new-in-windows-app-sdk-1-6/).
- **Languages.**
  - C# and C++/WinRT are supported.
  - `windows-app-rs` was archived in 2022 (https://github.com/microsoft/windows-app-rs).
  - Microsoft's `windows-reactor`, a declarative Rust UI over WinUI 3, is in preview since 2026
    (https://github.com/microsoft/windows-rs/pull/4479, https://github.com/microsoft/windows-rs/pull/5000).
  - So is its C# twin Microsoft.UI.Reactor (https://microsoft.github.io/microsoft-ui-reactor/latest/).
  - The XAML compiler is Windows-only, so WinUI C# builds need Windows
    (https://learn.microsoft.com/en-us/answers/questions/5738504/window-app-sdk-or-win-ui).
- **Calling Rust from C#.**
  - UniFFI supports Kotlin, Swift, Python and Ruby itself; C# comes through NordSecurity's `uniffi-bindgen-cs`,
    v0.12.1 for UniFFI 0.32.2, pinned per version (https://github.com/mozilla/uniffi-rs,
    https://github.com/NordSecurity/uniffi-bindgen-cs).
  - `csbindgen` generates raw P/Invoke (https://github.com/Cysharp/csbindgen).
- **Rust cores under native UIs.**
  - Matrix rust-sdk under Element X (https://element.io/blog/element-x-ignition/).
  - Mozilla application-services (https://github.com/mozilla/application-services).
  - Bitwarden's SDK (https://contributing.bitwarden.com/architecture/sdk/internal).
  - LiveView Native's core (https://github.com/liveview-native/liveview-native-core).
  - No large shipped WinUI app on a UniFFI core was found. OwnWing's would be early: a risk § 8 counts.
- **Composition motion.**
  - Springs: https://learn.microsoft.com/en-us/windows/uwp/composition/spring-animations
  - Connected animations: https://learn.microsoft.com/en-us/windows/apps/design/motion/connected-animation
  - Scroll-driven expressions: https://learn.microsoft.com/en-us/windows/apps/develop/composition/scroll-input-animations
  - `InteractionTracker`: https://learn.microsoft.com/en-us/windows/uwp/composition/interaction-tracker-manipulations
  - Property animations: https://learn.microsoft.com/en-us/windows/apps/design/motion/xaml-property-animations
- **Swipe and pull-to-refresh are touch accelerators** (https://learn.microsoft.com/en-us/windows/apps/design/controls/swipe,
  https://learn.microsoft.com/en-us/windows/apps/design/controls/pull-to-refresh).
- **Who draws real WinUI controls.** Only MAUI and Uno's Windows target
  (https://learn.microsoft.com/en-us/windows/apps/windows-dotnet-maui,
  https://microsoft.github.io/react-native-windows/docs/new-architecture).
- **Microsoft's own server-driven UI.** The Windows widgets board renders Adaptive Cards
  (https://learn.microsoft.com/en-us/windows/apps/develop/widgets/widgets-create-a-template).
- **Fluent UI System Icons:** MIT, about 2,900 names (https://github.com/microsoft/fluentui-system-icons).

## 8. Feasibility

### 8.1 Is it possible?

Yes, on every platform, with the limits of § 4. Every ✅ row of appendix A maps to a public, stable API on its
platform:
- **iOS 26:** the app's floor.
- **Android:** Compose 1.13 and Material 3 1.5 in the app's BOM. Material Expressive's shapes are still experimental,
  as the app already opts in.
- **Windows:** Windows App SDK 2.x.
- **The web:** browsers with View Transitions and scroll-driven animations; the fallbacks are named.

Nothing needs a private API, a web view on the iPhone, or downloaded code.

### 8.2 What it costs

In engineer-weeks per lane. With coding agents doing patterned renderer work (the repo's practice: Sonnet for
renderers, Opus for the spec and merges), lanes run in parallel and calendar time is set by the longest lane.

| Phase | Spec, SDKs, core | iPhone, Mac | Android | Windows | Web | Total |
|---|---|---|---|---|---|---|
| 0. Foundations: the twin harness, `requires` and lowering, `ui-core`, the iPhone and Android moved onto it (their evaluators deleted), the `windows-reactor` spike | 11.5 | 2 + 3 (twins) | 2 + 2 (twins) | 1 (spike) | 1 (twins) | 22.5 |
| 1. Windows reaches revision 3 (a WinUI app: hub, sign-in as the desktop client, Windows Hello step-up, every revision 3 block, cache, accessory) and the Mac renderer; a Windows column in `tools/agent/parity.md` | 1 | 3 (Mac) | — | 15 | — | 19 |
| 2. Revision 4, motion | 2 | 2 | 2.5 | 2.5 | 3 | 12 |
| 3. Revision 5, interaction | 1.5 | 2 | 2.5 | 2.5 | 2.5 | 11 |
| 4. Revision 6, look | 2 | 1.5 | 2 | 2 | 1.5 | 9 |
| 5. Revision 7, structure | 2 | 3 | 3.5 | 4 | 3.5 | 16 |
| 6. Revision 8, assets, logic, islands | 4 | 2.5 | 2.5 | 3 | 2 | 14 |
| 7. Revision 9, beyond the screen | 2 | 5 | 3.5 | 2.5 | 2 | 15 |
| **All** | **26** | **24** | **20.5** | **32.5** | **15.5** | **≈ 120** |

**Calendar.** Phase 1 runs in its own lane beside Phases 2–3; the Windows lane then follows each revision one phase
behind the others. That comes to about 7–9 months for the whole plan, with motion (the owner's first ask) on three
platforms within about 2½ months.

### 8.3 Risks

| Risk | Likelihood, impact | What lowers it |
|---|---|---|
| WinUI C# builds need Windows: `checks.sh` runs in Linux Docker today | certain, medium | a `windows` check area that runs on a Windows runner in CI and on a Windows machine or VM locally (planned); the core's C ABI tested on Linux; the `windows-reactor` spike may keep Windows in Docker |
| `uniffi-bindgen-cs` is third-party 0.x and lags UniFFI by a minor version | likely, low | pin UniFFI to its version; the core's foreign API is small (open a screen, send a `set` or an event, run an action, receive deltas, about twenty calls), so a hand-written C ABI with `csbindgen` is a fallback of days |
| No large WinUI app runs on a UniFFI core yet | certain, medium | the core is plain data across the boundary (JSON or flat records per delta), no callbacks into C# on the hot path, batched deltas |
| Compose shared elements need an animation scope at every swap | likely, medium | the renderer wraps `if` and `switch` swaps holding a `match` in `AnimatedContent`; the twins measure the cost (F5) |
| SwiftUI identity and type erasure in an interpreter | possible, high | enum dispatch, `.id` only from `key`, Observation per node; twins 3, 8 and 12 test it |
| Web FLIP on long lists | possible, low | animate only items in or near the viewport |
| App Review objects to the size of the vocabulary or to machines | unlikely, high | the closed vocabulary and § 7.2's argument in the review notes; machines are optional and arrive last; precedents (DivKit, Adaptive Cards, Airbnb) |
| The core's size with ICU4X data | likely, low | data filtered to 54 languages; the 4 MB budget is checked in CI |
| Four renderers for every feature strain parity | certain, medium | the twin suite and vectors make "done" mechanical; the promotion rule keeps the vocabulary from sprawling; dated "later" cells stay visible |
| Windows App SDK moves a major version every six months (2.0 serviced to 2027-04-29) | certain, low | track the current major; Native AOT and self-contained deployment pin what the app ships with |

### 8.4 What the repository gains

- **New areas:**
  - `packages/crates/ui-core` (planned), the shared runtime;
  - the WinUI app in `clients/desktop/windows` (rewritten), with a tree `tools/agent/trees/windows.md` (planned) and
    a Windows skill beside `ownwing-android` (planned);
  - `packages/contracts/ui/twins/` (planned).
- **What goes:**
  - `UICore`'s evaluator family and the Kotlin `adaptive/expr` (planned removal) once each app runs on the core;
  - the Windows tray-only binary.
- **What stays:** the TypeScript runtime as the reference.

## 9. The phased plan

Each phase is one revision of the spec and ships on the web, the iPhone and Android together (the parity rule). The
Mac rides with the iPhone. Windows follows one phase behind after Phase 1, with dated "Windows later" cells. Fidelity
is cumulative on the iPhone column.

| Phase | Ships | Fidelity after | Bookkeeping audit gaps closed |
|---|---|---|---|
| **0. Foundations** | the twin suite and its baselines (F2–F5 measured for the first time); `X-OwnWing-UI-Revision`, `requires`, server-side lowering, mandatory `fallback` above `requires`; `ui-core` with UniFFI bindings, ICU4X formatting, dependency-tracked state; iPhone and Android on the core, their evaluators deleted; the `windows-reactor` spike's verdict | 49 % (no new capability; F2–F5 get numbers) | version skew ("adaptive needs fallbacks or a minimum-app check") |
| **1. Windows and the Mac reach revision 3** | the WinUI 3 app (hub, Files, sign-in, Windows Hello step-up, the tray inside), every revision 3 block on WinUI; the Mac's `UIFeature` | Windows 0 → 49 % | — |
| **2. Revision 4, motion** | motion intents and exact curves with vectors; `set.then`; required layout animation (web FLIP); transition objects; `match` and zoom navigation; `keyframes`; `animated` state; `contentTransition`, `icon.effect`, `feedback`; the Reduce Motion rule | 56 % | **G8** (blur-in titles, FLIP reorder, view transitions) |
| **3. Revision 5, interaction** | `track` and `release` with velocity; drive tables; `onDoubleTap`, `onRotate`, hover, press, `simultaneous`; reorder and `move()`; `onDrop`; focus, `onSubmit`, keyboard bar; shortcut alternatives; the web's camera prompt; `a11y.actions`, `adjust`, `order`; `list.selection` | 63 % | **G9** (chords on iPhone and iPad, through alternatives); **G6** made explicit (a designed one-tap prompt; still a browser rule) |
| **4. Revision 6, look** | `text.spans`, font design and spacing; the full icon set with Fluent names; symbol modes; materials and glass; shadow objects, filters, masks, blend, 3D rotation; angular and mesh gradients; `environment`, `styles` and `use`; accessibility settings in `env` | 71 % | "dense authoring" (styles shrink long forms) |
| **5. Revision 7, structure** | `flow`, `fits`, safe areas and insets, `measure`, scroll snapping, margins and position, pinned headers, `split` and inspector, `primaryAction`, toolbar placements, tab minimising and search, sheet options, `popover`, confirmation sheets, `disclosure`, `buttons`, `carousel`, list index and row styling, search scopes and suggestions, menu previews and checked items, `back.to`, date picker styles | 83 % | the floating action button on Quick add (screen 6) |
| **6. Revision 8, assets, logic, islands** | the `lottie` block (dotLottie, expressions off); `computed`, `http.optimistic`, machines and `send`; patches and `prefetch`; chart selection, rules and scrolling; map lines and areas; path morphing; the named `effect` catalog; native islands | 88 % | live totals without a round trip (the derived-values latency note) |
| **7. Revision 9, beyond the screen** | deep links; local notifications (`notify`); widgets from a widget subset of blocks (WidgetKit, Glance, the Windows widgets board through Adaptive Cards); the accessory as a Live Activity started on the device; manifest-declared intents behind one generic App Intent and App Action; system search for items a source marks `index`; the opt-in outbox | 91 % | offline writes (interaction 70), opted in per screen |

**The audit after the plan.**
- **Screens:** 58 of 59 exact (98 %); Quick add keeps one browser rule (the camera needs a tap on the web).
- **Interactions:** 69 of 71 exact (97 %), 71 of 71 buildable. The remaining 🟡 are that browser rule and offline
  writes, which are opted into, not default.

**Order, and why.**
1. **Foundations first:** without the harness, "fidelity" is an opinion. Without the core, every later revision is
   written four times.
2. **Motion next:** it is the owner's explicit ask and the largest gap a person notices.
3. **Interaction, look, structure:** in the order of what screens use most.
4. **Logic, assets and islands:** last, because they carry the most review and security weight.

## 10. Decisions for the owner

The owner accepted every recommendation on 2026-12-06 and kept WinUI 3 for Windows (rather than the web renderer in
a native window). The last column is now the decision.

| # | Decision | Options | Recommendation (accepted) |
|---|---|---|---|
| D1 | The spec's shape | **evolve version 1** (revisions 4–9, additive, `requires` + lowering) · a version 2 reset | evolve: no extension migrates, nothing old is kept beside the new |
| D2 | The runtime | **a Rust core for the iPhone, Mac, Android and Windows; the web keeps the TypeScript runtime** · the core also as WebAssembly for the web (one implementation, a few hundred KB more on first load) · keep a port per platform (four with Windows) | the Rust core for native, TypeScript for the web; revisit WebAssembly after Phase 2 with a measured bundle |
| D3 | Windows | **W1: C# on WinUI 3, Native AOT, built on a Windows runner** · W2: Rust on `windows-reactor` (preview) · and: **one Windows app** (hub, modules, adaptive, the tray and sync inside) or a separate app beside the tray | W1, with W2 spiked in Phase 0; one Windows app |
| D4 | Embedded animation | **dotLottie only, expressions off** · also Rive later (richer data binding, proprietary editor) · none | dotLottie only |
| D5 | Logic on the device | `computed` and optimistic updates · **plus finite state machines as data** (revision 8) · stop at expressions | all three; machines last, so the rest ships before any review question |
| D6 | The escape hatch | **native islands** (a compiled view per block, fallback where absent) beside whole modules · whole modules only | islands, with § 4.2's criteria and the promotion rule |
| D7 | Motion intents | **native per platform** (iOS springs, Material's motion scheme, Fluent) with exact curves on request · identical curves everywhere | native intents |
| D8 | The support window | **three revisions lowered**, older apps see "Update the app" · two · five | three |
| D9 | Phase order | **foundations, then motion, Windows in a parallel lane** · Windows before motion · motion before the core | foundations first |

## Appendix A. The checklist

Revisions 4–9 are this plan's phases 2–7. "3" means already in revision 3; "out" means it stays out of reach (§ 4).

**A. Layout** (17 items: 50 % → 91 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| A1 | Stacks with spacing and alignment | `VStack` `HStack` `ZStack` | `Column` `Row` `Box` | ✅ | ✅ | 3 | § 4.2 |
| A2 | Lazy stacks and grids, adaptive columns, spans | `LazyVStack` `LazyVGrid` `Grid` | `LazyColumn` `LazyVerticalGrid` | ✅ | ✅ | 3 | § 4.2 |
| A3 | Frames: fixed, min, max, fill, aspect ratio, grow | `.frame` `.aspectRatio` `.layoutPriority` | `Modifier.size` `weight` | ✅ | ✅ | 3 | § 5 |
| A4 | Layering: overlay and background views | `.overlay` `.background(content:)` | `Box` + `matchParentSize` | ✅ | ✅ | 3 | `overlay` |
| A5 | Absolute placement in a coordinate space | `.offset` in a named space | `Modifier.offset` | ✅ | ✅ | 3 | `absolute` |
| A6 | Safe areas: ignore, inset content into them | `.ignoresSafeArea` `.safeAreaInset` | `WindowInsets` `Scaffold` slots | ❌ | ✅ | 7 | `safeArea`, `insets` |
| A7 | Wrapping flow layout (chips, tags) | custom `Layout` | `FlowRow` | ❌ | ✅ | 7 | `flow` primitive |
| A8 | Any custom layout algorithm | the `Layout` protocol | `Layout` / `MeasurePolicy` | ❌ | ❌ | out | out: an algorithm is code (§ 7) |
| A9 | First layout that fits | `ViewThatFits` | `SubcomposeLayout` | ❌ | ✅ | 7 | `fits` primitive |
| A10 | A block reads its own size | `GeometryReader` `.onGeometryChange` | `onSizeChanged` `BoxWithConstraints` | 🟡 | ✅ | 7 | `measure` → `self.size` (today only `box` in `absolute`) |
| A11 | Custom alignment guides across stacks | `alignmentGuide` `HorizontalAlignment` ids | `alignBy` `AlignmentLine` | 🟡 | 🟡 | 7 | baseline and first/last text baseline only |
| A12 | Scroll: paging, view-aligned snapping, content margins | `.scrollTargetBehavior` `.contentMargins` | `HorizontalPager` `SnapFlingBehavior` | 🟡 | ✅ | 7 | `scroll.snap`, `margins` (paging only today) |
| A13 | Scroll position bound to state, scroll to an item | `.scrollPosition(id:)` `ScrollViewReader` | `LazyListState` | 🟡 | ✅ | 7 | `scroll.position` (only the `scroll` action today) |
| A14 | Pinned section headers in lazy stacks | `LazyVStack(pinnedViews:)` | `stickyHeader` | ❌ | ✅ | 7 | `section.pinned` |
| A15 | List-detail and sidebar layouts on wide screens | `NavigationSplitView` | `ListDetailPaneScaffold` | ❌ | ✅ | 7 | `split` block |
| A16 | Right-to-left mirroring | `layoutDirection` | `LocalLayoutDirection` | ✅ | ✅ | 3 | § 5 |
| A17 | Layout that adapts to text size | `dynamicTypeSize` + `AnyLayout` | `LocalDensity.fontScale` | 🟡 | ✅ | 7 | `env.textScale`, `fits` |

**B. Text** (9 items: 50 % → 89 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| B1 | System text styles with Dynamic Type | `.font(.headline)` | `MaterialTheme.typography` | ✅ | ✅ | 3 | § 3 |
| B2 | Weight, italic, strike, monospaced digits | `.fontWeight` `.monospacedDigit` | `FontWeight` `tnum` | ✅ | ✅ | 3 | `text` |
| B3 | Mixed styles inside one text | `Text` + `AttributedString` | `AnnotatedString` | 🟡 | ✅ | 6 | `text.spans` (only the `richtext` block today) |
| B4 | Font design and width: rounded, serif, mono, condensed | `.fontDesign` `.fontWidth` | `FontFamily` / `wdth` axis | ❌ | ✅ | 6 | `design`, `width` |
| B5 | Fonts of the app's own choosing | `Font.custom` | `FontFamily(Font(...))` | ❌ | ❌ | out | out: platform fonts only, by design (§ 11) |
| B6 | Line spacing, tracking, kerning | `.lineSpacing` `.tracking` `.kerning` | `lineHeight` `letterSpacing` | ❌ | ✅ | 6 | `leading`, `tracking` |
| B7 | Truncation, line limits, shrinking to fit | `.lineLimit` `.minimumScaleFactor` | `maxLines` autosize | 🟡 | ✅ | 6 | `minScale` |
| B8 | Selectable text | `.textSelection` | `SelectionContainer` | ✅ | ✅ | 3 | `selectable` |
| B9 | Animated text changes (rolling digits) | `.contentTransition(.numericText())` | `AnimatedContent` per digit | 🟡 | ✅ | 4 | `contentTransition` (`text.count` only today) |

**C. Images, symbols, drawing** (10 items: 40 % → 90 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| C1 | Remote images through the signed-in client | `AsyncImage` | Coil | ✅ | ✅ | 3 | `image` |
| C2 | System symbols by name | `Image(systemName:)` | Material Symbols | 🟡 | ✅ | 6 | 113 glyphs → the full generated twin set (~1,100) |
| C3 | Symbol rendering modes and variable values | `.symbolRenderingMode` `variableValue` | `FILL`/`GRAD` axes | ❌ | ✅ | 6 | `icon.mode`, `icon.value` |
| C4 | Symbol effects: bounce, pulse, replace, wiggle, breathe | `.symbolEffect` | axis + scale keyframes | ❌ | ✅ | 4 | `icon.effect` |
| C5 | Shapes with fill and stroke | `Rectangle` `Capsule` … | `Shape` + `Canvas` | ✅ | ✅ | 3 | `shape` |
| C6 | Paths and arcs | `Path` | `Path` | ✅ | ✅ | 3 | `path` |
| C7 | Shape and path morphing | `animatableData` | `Morph` (`graphics-shapes`) | ❌ | ✅ | 8 | `path` `d` tweening, `shape` morph |
| C8 | Free immediate-mode drawing | `Canvas` | `Canvas` | 🟡 | 🟡 | 3 | paths and shapes; no draw loop |
| C9 | GPU shaders | `.colorEffect` `.layerEffect` (Metal) | `RuntimeShader` (AGSL) | ❌ | 🟡 | 8 | a fixed catalog of named effects; never shader source (§ 7) |
| C10 | Vector animation assets | Lottie / Rive views | Lottie / Rive views | ❌ | ✅ | 8 | `lottie` block (dotLottie) |

**D. Visual effects** (10 items: 35 % → 95 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| D1 | Colour tokens in light and dark | `Color` assets | `ColorScheme` | ✅ | ✅ | 3 | § 3 |
| D2 | Linear and radial gradients | `LinearGradient` `RadialGradient` | `Brush` | ✅ | ✅ | 3 | fills |
| D3 | Angular and mesh gradients | `AngularGradient` `MeshGradient` | `sweepGradient`, `drawVertices` | ❌ | 🟡 | 6 | `angular` exact; `mesh` approximated on Android and web |
| D4 | Materials: blur behind | `.background(.regularMaterial)` | translucent tonal surface | 🟡 | ✅ | 6 | `material` fill (only the accessory today) |
| D5 | Liquid Glass | `.glassEffect` `GlassEffectContainer` | M3 Expressive surfaces | ❌ | ✅ | 6 | `material: glass`; Android and web draw their idiom |
| D6 | Shadows of any colour and radius | `.shadow(color:radius:x:y:)` | `Modifier.shadow` | 🟡 | ✅ | 6 | `shadow` object (three sizes today) |
| D7 | Filters: blur, saturation, brightness, contrast, greyscale | `.blur` `.saturation` … | `RenderEffect` / `ColorMatrix` | ❌ | ✅ | 6 | `filters` |
| D8 | Masks and clipping to any shape | `.mask` `.clipShape` | `Modifier.clip` + `drawWithContent` | 🟡 | ✅ | 6 | `clip` shape, `mask` gradient (radius only today) |
| D9 | Blend modes and compositing groups | `.blendMode` `.compositingGroup` | `BlendMode` `graphicsLayer` | ❌ | ✅ | 6 | `blend`, `group` |
| D10 | 3D rotation, anchors for scale and rotation | `.rotation3DEffect` `.scaleEffect(anchor:)` | `graphicsLayer` `rotationX/Y` `transformOrigin` | ❌ | ✅ | 6 | `rotation3d`, `anchor` |

**E. Motion** (18 items: 36 % → 97 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| E1 | Implicit animation when a value changes | `.animation(_:value:)` | `animate*AsState` | ✅ | ✅ | 3 | `animate` |
| E2 | Explicit animation of a state change | `withAnimation` | `Animatable.animateTo` | ✅ | ✅ | 3 | `set.animate` |
| E3 | Spring presets and parameters | `.smooth` `.snappy` `.bouncy` `.spring(duration:bounce:)` | `spring(dampingRatio, stiffness)`, `MotionScheme` | 🟡 | ✅ | 4 | `motion` presets (duration and bounce only today) |
| E4 | Timing curves: ease in, out, custom cubic Bézier | `.timingCurve` | `CubicBezierEasing` | 🟡 | ✅ | 4 | `curve` |
| E5 | Delay, speed, repeat, autoreverse | `.delay` `.speed` `.repeatForever` | `repeatable` `infiniteRepeatable` | ❌ | ✅ | 4 | `motion.delay`, `repeat` |
| E6 | Basic transitions: opacity, scale, slide | `.transition` | `AnimatedVisibility` | ✅ | ✅ | 3 | `transition` |
| E7 | Rich transitions: move from an edge, offset, blur, push, combined, asymmetric | `.move(edge:)` `.push` `.combined` `.asymmetric` | `slideIn` `+` `EnterTransition` | ❌ | ✅ | 4 | `transition` object |
| E8 | Layout animation: items glide to new places | automatic inside `withAnimation` | `Modifier.animateItem` `animateContentSize` | 🟡 | ✅ | 4 | required of every renderer (web: FLIP) |
| E9 | Shared geometry within a screen | `matchedGeometryEffect` | `SharedTransitionLayout` `sharedElement` | ❌ | ✅ | 4 | `match` |
| E10 | Shared element / zoom transition across screens | `.navigationTransition(.zoom)` `.matchedTransitionSource` | `sharedBounds` in Navigation | ❌ | ✅ | 4 | `navigate.transition` |
| E11 | Keyframe animation, per-property tracks | `keyframeAnimator` | `keyframes { }` | ❌ | ✅ | 4 | `keyframes` |
| E12 | Phase animation (a sequence of states) | `phaseAnimator` | `Transition` + `updateTransition` | ❌ | ✅ | 4 | `keyframes` steps |
| E13 | Animation completion | `withAnimation(completion:)` | `animateTo` suspend return | ❌ | ✅ | 4 | `set.animate.then` |
| E14 | Springs that keep the finger's velocity | `.interpolatingSpring(initialVelocity:)` | `Animatable.animateTo(initialVelocity)` | ❌ | ✅ | 5 | `release` on gesture state |
| E15 | Scroll-driven effects: parallax, fade and scale by position | `.scrollTransition` `.visualEffect` | `graphicsLayer` from `LazyListState` | ❌ | ✅ | 5 | `drive` from `scroll` |
| E16 | Any number animated (custom animatable values) | `Animatable` protocol | `Animatable<Float>` | 🟡 | ✅ | 4 | `animated` state (only `count` and visual props today) |
| E17 | Clock-driven per-frame drawing | `TimelineView(.animation)` | `withFrameNanos` | 🟡 | 🟡 | 3 | `timer`, repeating `keyframes`; no per-frame expressions |
| E18 | Reduce Motion respected | `accessibilityReduceMotion` | `ANIMATOR_DURATION_SCALE` | ✅ | ✅ | 3 | § 3; § 4 of this design refines it |

**F. Gestures and input** (13 items: 54 % → 92 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| F1 | Tap, double tap, tap count | `onTapGesture(count:)` | `detectTapGestures(onDoubleTap)` | 🟡 | ✅ | 5 | `onDoubleTap` |
| F2 | Long press | `onLongPressGesture` | `detectTapGestures(onLongPress)` | ✅ | ✅ | 3 | `onLongPress` |
| F3 | Drag with translation, position, velocity | `DragGesture` | `detectDragGestures` | ✅ | ✅ | 3 | `onDrag` |
| F4 | Pinch and rotate | `MagnifyGesture` `RotateGesture` | `detectTransformGestures` | 🟡 | ✅ | 5 | `onRotate` (pinch only today) |
| F5 | Gesture composition: simultaneous, sequenced, exclusive | `.simultaneously` `.sequenced` `.exclusively` | `awaitEachGesture` | 🟡 | 🟡 | 5 | long press then drag, and `simultaneous`; not arbitrary graphs |
| F6 | Gesture state that resets itself | `@GestureState` `.updating` | `Animatable` + `snapTo` | ❌ | ✅ | 5 | `onDrag.bind` |
| F7 | Drag and drop of items and files | `.draggable` `.dropDestination` | `dragAndDropSource/Target` | ❌ | 🟡 | 5 | files in, items within a screen; no custom types across apps |
| F8 | Reordering in lists | `.onMove` `EditButton` | custom drag in `LazyColumn` | 🟡 | ✅ | 5 | `list.reorder` (by hand with `onDrag` today) |
| F9 | Hover and pointer effects | `.hoverEffect` `.onHover` | `hoverable` `PointerIcon` | ❌ | ✅ | 5 | `hover`, `onHover` |
| F10 | Press feedback on any tappable block | `ButtonStyle` `configuration.isPressed` | `indication` ripple | 🟡 | ✅ | 5 | `press` (platform default only today) |
| F11 | Focus: move focus, submit, keyboard return key | `@FocusState` `.focused` `.onSubmit` `.submitLabel` | `FocusRequester` `ImeAction` | 🟡 | ✅ | 5 | `focus` action, `onSubmit`, `submitLabel` (`autofocus` only today) |
| F12 | Keyboard shortcuts | `.keyboardShortcut` | `onPreviewKeyEvent` | ✅ | ✅ | 3 | § 4.4 |
| F13 | Pull to refresh | `.refreshable` | `PullToRefreshBox` | ✅ | ✅ | 3 | `onRefresh` |

**G. Controls** (15 items: 67 % → 100 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| G1 | Buttons: bordered, prominent, plain, destructive, sizes | `.buttonStyle` `.controlSize` | `Button` `FilledTonalButton` | ✅ | ✅ | 3 | `button` |
| G2 | Glass and capsule button styles | `.buttonStyle(.glass)` | M3E shapes | ❌ | ✅ | 6 | `button.style: glass` |
| G3 | Toggle, slider, stepper | `Toggle` `Slider` `Stepper` | `Switch` `Slider` | ✅ | ✅ | 3 | `field` |
| G4 | Pickers: menu, inline, segmented, wheel | `Picker` styles | `ExposedDropdownMenuBox` … | ✅ | ✅ | 3 | `field picker` |
| G5 | Date pickers: compact, graphical calendar, wheel | `DatePicker` `.datePickerStyle` | `DatePicker` `DateRangePicker` | 🟡 | ✅ | 7 | `dateStyle`, ranges |
| G6 | Text fields: secure, multiline, content types, keyboards | `TextField` `SecureField` | `OutlinedTextField` | ✅ | ✅ | 3 | `field` |
| G7 | Search with scopes, suggestions, tokens | `.searchable` `.searchScopes` `.searchSuggestions` | `SearchBar` + chips | 🟡 | ✅ | 7 | `search.scopes`, `suggestions` |
| G8 | Menus with sections, toggles, checkmarks, nested levels | `Menu` `Section` `Toggle` in menu | `DropdownMenu` | 🟡 | ✅ | 7 | menu items `checked`, sections, depth 3 |
| G9 | Context menu with a preview | `.contextMenu(menuItems:preview:)` | long-press sheet | 🟡 | ✅ | 7 | `menuPreview` |
| G10 | Gauges and progress | `Gauge` `ProgressView` | `CircularProgressIndicator` | ✅ | ✅ | 3 | `chart gauge` `progress` |
| G11 | Colour picker | `ColorPicker` | a palette dialog | ✅ | ✅ | 3 | `field color` |
| G12 | Photos, camera, scanner, files | `PhotosPicker` VisionKit `.fileImporter` | photo picker, camera | ✅ | ✅ | 3 | § 4.12.3 |
| G13 | Share sheet | `ShareLink` | `ACTION_SEND` | ✅ | ✅ | 3 | `share` |
| G14 | Disclosure groups and outlines | `DisclosureGroup` `OutlineGroup` | expandable `ListItem` | ❌ | ✅ | 7 | `disclosure` block |
| G15 | Control groups and button groups | `ControlGroup` | `ButtonGroup` (M3E) | ❌ | ✅ | 7 | `buttons` block |

**H. Lists and collections** (8 items: 62 % → 100 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| H1 | List styles: inset grouped, grouped, plain | `.listStyle` | segmented lists | ✅ | ✅ | 3 | `list` |
| H2 | Swipe actions on both edges | `.swipeActions` | `SwipeToDismissBox` | ✅ | ✅ | 3 | `row.swipe` |
| H3 | Paging: load more at the end | `.onAppear` of the last row | `LazyListState` | ✅ | ✅ | 3 | `onEnd` |
| H4 | Selection and edit mode in lists | `List(selection:)` `EditButton` | selection state | ❌ | ✅ | 5 | `list.selection` (`table` only today) |
| H5 | Row customisation: insets, separators, backgrounds | `.listRowInsets` `.listRowSeparator` `.listRowBackground` | `ListItem` colors | 🟡 | ✅ | 7 | `row.insets`, `separator`, `background` |
| H6 | Section index | `.sectionIndexLabel` (iOS 26) | fast scroller | ❌ | ✅ | 7 | `list.index` |
| H7 | Carousels | paged `ScrollView` | `HorizontalMultiBrowseCarousel` | 🟡 | ✅ | 7 | `carousel` block |
| H8 | Dense sortable tables | `Table` (iPad) | custom | ✅ | ✅ | 3 | `table` |

**I. Navigation and presentation** (13 items: 58 % → 100 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| I1 | Navigation stack with swipe back | `NavigationStack` | Navigation Compose, predictive back | ✅ | ✅ | 3 | `navigate` |
| I2 | Large titles and title display | `.navigationTitle` `.toolbarTitleDisplayMode` | `LargeTopAppBar` | ✅ | ✅ | 3 | `largeTitle` |
| I3 | Toolbars: primary and overflow items, badges | `.toolbar` | `TopAppBar` actions | ✅ | ✅ | 3 | § 4.4 |
| I4 | Bottom bar, keyboard bar, floating action | `.toolbar(placement: .bottomBar/.keyboard)` | `BottomAppBar` `FloatingActionButton` `FloatingToolbar` | ❌ | ✅ | 7 | `placement`, `primaryAction` |
| I5 | Tabs: sidebar-adaptable, minimise on scroll, search tab | `TabView` `.tabViewStyle(.sidebarAdaptable)` `.tabBarMinimizeBehavior` | `NavigationSuiteScaffold` | 🟡 | ✅ | 7 | `tabs.minimize`, `role: search` |
| I6 | Sheets: detents, background interaction, dismiss lock | `.presentationDetents` `.interactiveDismissDisabled` | `ModalBottomSheet` | 🟡 | ✅ | 7 | `sheet.interaction`, `dismissible`, fraction detents |
| I7 | Full-screen covers | `.fullScreenCover` | full-screen dialog | ✅ | ✅ | 3 | `present: fullScreen` |
| I8 | Popovers | `.popover` | `Popup` / menu | ❌ | ✅ | 7 | `popover` (a sheet on phones) |
| I9 | Alerts and confirmation dialogs | `.alert` `.confirmationDialog` | `AlertDialog` / bottom sheet | 🟡 | ✅ | 7 | `confirm.style: sheet` |
| I10 | Inspector panes | `.inspector` | supporting pane | ❌ | ✅ | 7 | `split.inspector` |
| I11 | Programmatic navigation: pop to root, replace the stack | `NavigationPath` | `popBackStack` | 🟡 | ✅ | 7 | `back.to` |
| I12 | Deep links into a screen from outside the app | `.onOpenURL` | intent filters | 🟡 | ✅ | 9 | `ownwing://<ext>/<path>` universal link |
| I13 | A bar across screens (now playing, timer) | `.tabViewBottomAccessory` | bottom slot | ✅ | ✅ | 3 | accessory |

**J. State, data, logic** (11 items: 59 % → 91 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| J1 | Local state and two-way bindings | `@State` `Binding` | `mutableStateOf` | ✅ | ✅ | 3 | § 7 |
| J2 | Derived values computed once | computed properties | `derivedStateOf` | ❌ | ✅ | 8 | `computed` |
| J3 | Conditionals and lists | `if` `ForEach` | `if` `items` | ✅ | ✅ | 3 | `if` `repeat` |
| J4 | Loading, paging, refresh, live events | `.task` `AsyncSequence` | `LaunchedEffect` `Flow` | ✅ | ✅ | 3 | § 6 |
| J5 | Optimistic updates with rollback | local mutation + revert | same | 🟡 | ✅ | 8 | `http.optimistic` |
| J6 | Server pushes a change to one item | observable model | `StateFlow` | ❌ | ✅ | 8 | `patch` events (JSON Patch) |
| J7 | Offline reading | local cache | local cache | ✅ | ✅ | 3 | § 12 |
| J8 | Offline writes, replayed later | local queue | WorkManager | ❌ | 🟡 | 9 | outbox, opted in per action |
| J9 | Persisted preferences | `@AppStorage` | `DataStore` | ✅ | ✅ | 3 | `persist` |
| J10 | Multi-step local flows and validation | view model logic | view model logic | 🟡 | ✅ | 8 | `machine` |
| J11 | Arbitrary algorithms on the device | Swift code | Kotlin code | 🟡 | 🟡 | 3 | bounded expressions; the rest on the server |

**K. Accessibility** (7 items: 50 % → 86 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| K1 | Labels, hints, values, traits | `.accessibilityLabel` … | `semantics` | ✅ | ✅ | 3 | § 9 |
| K2 | Grouping elements | `.accessibilityElement(children:)` | `mergeDescendants` | ✅ | ✅ | 3 | § 9 |
| K3 | Custom actions on any element | `.accessibilityAction(named:)` | `customActions` | 🟡 | ✅ | 5 | `a11y.actions` (table rows only today) |
| K4 | Adjustable elements | `.accessibilityAdjustableAction` | `setProgress` semantics | ❌ | ✅ | 5 | `a11y.adjust` |
| K5 | Reading order and headings | `.accessibilitySortPriority` `.isHeader` | `traversalIndex` `heading()` | 🟡 | ✅ | 5 | `a11y.order` |
| K6 | Dynamic Type, Bold Text, contrast, transparency settings | environment values | `fontScale`, `isHighTextContrast` | 🟡 | ✅ | 6 | `env.boldText`, `env.contrast`, `env.reduceTransparency` |
| K7 | Custom rotors | `.accessibilityRotor` | — | ❌ | ❌ | out | no Android twin; headings and links rotors come free |

**L. Platform and system** (17 items: 35 % → 62 %)

| # | A compiled screen can… | SwiftUI | Compose | Today | Next | Rev | How |
|---|---|---|---|---|---|---|---|
| L1 | Haptics, imperative and on a value change | `.sensoryFeedback` | `HapticFeedback` | 🟡 | ✅ | 4 | `feedback` (the `haptic` action today) |
| L2 | Open links, Safari | `openURL` | Custom Tabs | ✅ | ✅ | 3 | `open` |
| L3 | Face ID step-up | LocalAuthentication | BiometricPrompt | ✅ | ✅ | 3 | § 4.5.2 |
| L4 | Clipboard | `UIPasteboard` | `ClipboardManager` | ✅ | ✅ | 3 | `copy` |
| L5 | Charts with selection, scrolling, annotations, rules | Swift Charts | Canvas | 🟡 | ✅ | 8 | `chart.select`, `rules`, `scroll` |
| L6 | Maps with pins | MapKit | MapLibre | ✅ | ✅ | 3 | `map` |
| L7 | Maps with routes, overlays, custom annotations | MapKit overlays | MapLibre layers | ❌ | 🟡 | 8 | `map.lines`, `areas`; custom annotation views stay out |
| L8 | Video and audio playback | AVKit | Media3 | ✅ | ✅ | 3 | `media` |
| L9 | Picture in picture, background audio | AVKit PiP, audio session | Media3 session | ❌ | ❌ | out | compiled module |
| L10 | Local notifications at a time | `UNUserNotificationCenter` | `AlarmManager` + notification | ❌ | ✅ | 9 | `notify` action |
| L11 | Home Screen widgets | WidgetKit | Glance | ❌ | 🟡 | 9 | glance documents (a widget subset of blocks) |
| L12 | Live Activities and the Dynamic Island | ActivityKit | live-update notification | ❌ | 🟡 | 9 | the accessory as a Live Activity, started on the device |
| L13 | Shortcuts, Siri, App Intents | App Intents | App Actions | ❌ | 🟡 | 9 | manifest-declared intents behind one generic intent |
| L14 | Spotlight and system search | Core Spotlight | AppSearch | ❌ | 🟡 | 9 | items a source marks `index` |
| L15 | Device APIs: Bluetooth, NFC, HealthKit, AR, custom camera UI, sensors | CoreBluetooth, ARKit … | the same | ❌ | ❌ | out | compiled module |
| L16 | Background work: refresh, uploads, location | BGTaskScheduler | WorkManager | ❌ | ❌ | out | compiled module |
| L17 | High-rate custom rendering: terminal, remote screen, games, 3D | Metal, RealityKit | Vulkan, SurfaceView | ❌ | ❌ | out | compiled module or a native island |

## Appendix B. Limits this design adds (to § 15 of the spec)

| What | Limit | Beyond it |
|---|---|---|
| Keyframe tracks per block / keyframes per track | 8 / 32 | refused by the validator |
| Points in a drive table / drives per screen | 16 / 200 | refused / the rest ignored and logged |
| `match` ids visible at once | 200 | the rest don't match (they crossfade) |
| `computed` entries / depth of `computed` reading `computed` | 128 / 16 | refused (a cycle is refused at any depth) |
| Machines per screen / states per machine / transitions per event | 8 / 64 / 32 | refused / refused / the event stops and logs |
| A machine's `after` | 100 ms – 24 h | refused |
| A `.lottie` file / playing at once | 2 MiB / 4 per screen | the error state / paused |
| A patch event / operations in one | 256 KiB / 500 | ignored and the source refetched |
| Prefetched screens per screen | 4 | the rest ignored |
| `variants` | a fifth of a document's blocks | a validator warning |
| Native islands per screen | 4 | the rest draw their `fallback` |
| Queued `http` actions (outbox) per person and extension | 100, 7 days | the oldest fail with "Couldn't send while offline" |
