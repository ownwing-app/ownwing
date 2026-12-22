---
name: ownwing-extension-screens
description: "Builds an OwnWing extension's screens as data, so the web, iPhone and Android apps draw them natively with no UI code of the extension's own: the document (title, toolbar, state, data sources, body), the blocks (list, row, detail, form, field, chart, tabs, sheet, map…), the primitives (stacks, grid, scroll, absolute, text, shape, path), the expression language (=state.x, helpers) and the actions (http, navigate, set, confirm, toast…), built with `@ownwing/sdk/ui` (TypeScript) or `ownwing::ui` (Rust), validated by `validate()`, `serve()`, the MCP tool `ownwing_validate_screen` and the tests, previewed with `./ownwing ext preview <id>`. Use when an extension needs a screen, a list, a form, a chart, a planner or a dashboard, when writing or fixing src/screens.ts, a `ui.entry` in a manifest, a screen that validates badly or draws wrong, or when someone says adaptive UI, screen document, blocks or renderer."
---

# An extension's screens, as data

An extension describes each screen as JSON (`GET <path>` answers a **screen document**); OwnWing's
web, iPhone and Android apps draw it with their own native controls, in OwnWing's look, light and dark,
the person's language when the extension has it, right to left, VoiceOver and TalkBack. The extension has **no web code and no iPhone
package**: Pomodoro (`extensions/pomodoro/src/screens.ts`: tabs, charts, sheets, an ambient idle screen, the accessory)
and everything `./ownwing ext new` makes work this
way. The specification every renderer follows is `packages/contracts/ui/README.md`; this skill is how to write
documents against it. A compiled iPhone module (`ownwing-extension-ios`) is only for what blocks can't
express (a terminal, screen sharing) and wins on the phone when present.

## The loop

1. The manifest says where the first screen is: `"ui": {"entry": "/api/ui/home"}`. Every other screen
   is a path the first one navigates to. A path is always on the extension's own address.
2. Build the document in code, per request, in the person's language (`t.t("…", "English")`):

   ```ts
   import { screen, list, section, repeat, row, expr, act, serve } from "@ownwing/sdk/ui";

   app.get("/api/ui/home", async (c) => {
     const t = await translatorFor(session.locale, c.req.header("accept-language"));
     return serve(screen({                       // serve() = validate (throws if wrong) + the media type
       title: t.t("notes.title", "Notes"), largeTitle: true,
       state: { query: "" },
       data: { notes: { url: "/api/notes", select: "items", on: ["changed"] } },
       events: { url: "/api/ui/events" },        // `changed` events refresh every source that lists them
       search: { bind: "query" },
       toolbar: [{ id: "add", label: t.t("notes.add", "New note"), icon: "add", action: act.navigate("/api/ui/notes/new", "sheet") }],
       body: list([section([repeat({
         items: expr("filter(data.notes, n => contains(lower(n.title), lower(state.query)))"),
         key: expr("note.id"), as: "note",        // the key reads the repeat's own name
         template: row({ title: "=note.title", accessory: "chevron", onTap: act.navigate("='/api/ui/notes/' + note.id") }),
       })])]),
     }));
   });
   ```
   Rust: `ownwing::ui` (feature `ui`) has the same builders (`vstack`, `row`, `Action::http`…) and `validate_document`.
3. Data goes in through `data` sources (GET paths of the extension, fetched by the renderer with the person's
   session) and out through `http` actions; side effects exist only as actions.
4. **Validate** at every layer: `serve()`/`assertValid()` in the server (an invalid screen is your bug: it
   answers 500 and the log lists every problem), the extension's tests (`validateDocument(doc)` must give no
   errors **and no warnings**, for each role and in a few languages: see `extensions/pomodoro/test/app.test.ts`),
   and the MCP tool **`ownwing_validate_screen`** (a coding agent passes a document, gets `{ok, errors, warnings}`).
5. **See it**: `npm run web && npm run build`, start the server with the two variables
   `./ownwing ext preview <id>` prints, open `http://127.0.0.1:8788/` (`?entry=/api/ui/other` opens another screen,
   `?theme=dark`): the web renderer signs in for you and draws exactly what the apps will. The iPhone:
   `tools/scripts/agent/mac.sh sim --route ext/<id>`. **Look at every web screen in a browser before calling it done**:
   Playwright screenshots at 375, 768 and 1280 wide, light and dark (the sidebar open and closed), beside OwnWing's
   and Files' at the same widths.
   Measure each shot against `ownwing-design`'s spacing checklist (SKILL.md § The spacing checklist): a screen
   that looks tight is fixed in the renderers' shared blocks (`tools/agent/trees/ui.md`), not with padding in the document.
   **The renderer's web must pass `ownwing-design`'s brand guide** (`.claude/skills/ownwing-design/references/brand.md`,
   its § 9 checklist at 375, 768 and 1280, light and dark, beside OwnWing or Files): the shell, the sidebar, the
   centred column and the phone's header and tab bar are OwnWing's, whatever the extension; a gap there is the
   renderer's to fix, never the document's.

## What a document is made of

| Part | Read |
|---|---|
| The document: `title`, `toolbar`, `state`, `data`, `events`, `search`, `onAppear`, `body` | `references/blocks.md` § The document |
| **Ready-made blocks** (native look for free): `list`, `settings`, `section`, `row`, `detail`, `form`, `field`, `button`, `menuButton`, `tabs`, `segmented`, `chart`, `map`, `media`, `empty`, `sheet`, `alert`, `progress` | `references/blocks.md` |
| **Revision 2 blocks**: `timer` (a live counter), `document` (an invoice PDF or image inside the page), `table` (sortable, resizable columns, totals), `richtext` (a safe email or note preview), and gradient fills | `references/blocks.md` § Revision 2 |
| **Revision 3 blocks and fields**: the manifest's `accessory` bar, `secret` and `tokens` fields, camera and scanner (`photo`), searchable pickers (`optionsFrom`), `donut`, `gauge` and `compact` charts, `path` arcs, pattern fills, `row.leading`, `text.count`, `download` and `capture` actions, toast Undo, `persist`, `accent`, shortcuts and badges, the maths and parsing helpers | `references/blocks.md` § Revision 3, `references/recipes.md` |
| **Revision 5**: the live barcode `scanner` (EAN, UPC, QR and more, the code in state and to `onScan`) | `references/blocks.md` § Revision 5 |
| **Primitives** (anything else): `vstack`, `hstack`, `zstack`, `overlay`, `absolute`, `grid`, `scroll`, `spacer`, `divider`, `text`, `image`, `icon`, `shape`, `path`, and `repeat`, `if`, `switch` | `references/blocks.md` |
| **Expressions**: a string starting with `=` (`"=state.done and not item.hidden"`), side-effect free, same result on every platform | `references/expressions-actions.md` |
| **Actions**: `http`, `navigate`, `back`, `set`, `refresh`, `more`, `open`, `share`, `copy`, `haptic`, `confirm`, `toast`, `scroll`, and revision 3's `download` and `capture` | `references/expressions-actions.md` |
| Recipes: search + swipe list, detail, form, sheet, tabs, charts, a week planner with drag, optimistic ticks; revision 3: an accessory, secret and token inputs, camera capture, downloads and Undo, rings and sparklines, a remembered accent | `references/recipes.md` |

Examples to copy are in `packages/contracts/ui/examples/` (tasks, a settings screen, an overview with charts, a month and
week planner built only from primitives, a diet and gym app: `fitness-*.json`, and the revision 2 blocks: `timer.json`, `document.json`, `table.json`, `richtext.json`, `gradients.json`; revision 3: `accessory.json`, `actions.json`, `charts.json`, `inputs.json`; revision 5: `scanner.json`); the JSON Schema
(`packages/contracts/ui/schema.json`) is the exact list of properties.

## Rules that save a round trip

- **The frame is the renderer's.** On the web your screens sit in OwnWing's app shell, the same as OwnWing's and
  Files' (`ownwing-design` `references/app-shell.md`): the brand pill with your mark and name and the sidebar toggle,
  your first screen's `tabs` as the sidebar's places (a place with id `settings` also opens from the avatar menu),
  you at the sidebar's foot, the phone's header and floating tab bar. Don't draw a frame, a title bar or a menu of
  your own; name each place's page with the document's `title` (it can follow the open tab). Don't draw a
  notifications screen either: with `notifications` in the manifest the frame adds a Notifications place under
  yours (a bell in the top bar at phone width or without places), read through your `/api/notifications`
  relay (`docs/extensions.md` § Notifications).
- **The phone's shell below 768 wide** (the layout follows the width only, as OwnWing and Files do): a
  transparent header with the brand pill, a round 44 search button when the screen has `search`, and the avatar;
  the places in the floating tab bar (the first four and **More**, a sheet of the rest, when there are more than
  five); the page ends above the tab bar and the accessory. Every target is 44 at least.
- **OwnWing's type and parts on the web**: body 15 / 1.5 in Geist, page titles 34 / 650 (28 on phones; set
  `largeTitle` for a place's page), the segmented control 40 tall with a 4 inset, toasts as a black pill at the
  bottom, menus and the spinner as OwnWing's. `ownwing-design` `references/brand.md` is the measure: pass its
  § 9 checklist beside OwnWing and Files before a screen is done.
- **Content is centred.** A page is a centred column (a `list` or `form` is one already; a stack of cards gets
  `maxWidth: 760`, `width: "fill"`, `alignSelf: "center"`) or one centred composition (`align: "center"`): never a
  part pinned to each far edge with empty space between, never a page left of an empty half.
- **Full screen is dark by default.** An `ambient` screen is drawn dark (true black) whatever the app's appearance,
  with a light or dark button beside Close that changes nothing else (README § 2.3): colour it with tokens only.

- **Ready-made first.** A `list` of `row`s with `swipe`, a `form` of `field`s, a `detail`, a `chart` are native on every platform
  for free; reach for primitives (`absolute`, `shape`, `path`) when no block fits. Blocks and primitives mix freely.
- **Tokens, not values**: colours (`accent`, `ink2`, `surface`, `danger`, `green`…), spaces (`sm`, `lg`), radii, text styles. A hex
  colour is the same in light and dark; avoid it.
- **Every word through `t`**, in English (no translating unless a language was asked for): the document is built per request, so every string is `t.t(id, English)`. Text that goes
  inside an expression goes through `JSON.stringify` (Pomodoro's `lit()`), never string-pasted; put a placeholder in the translated
  message and `replace()` it in the expression when the value is client-side (`replace(msg, "{query}", state.query)`).
- **Accessibility**: anything tappable or draggable needs text of its own or `a11y.label`; an `image` needs `alt` (or `decorative`);
  a `chart` wants `a11y.label` (a `donut`, `gauge` or `compact` one must have it). The validator refuses what a screen reader couldn't use.
- **Revision 5 needs an app that knows it.** An older app draws a `scanner`'s `fallback` (or the placeholder), and so does a device without a camera: always give it one, a text field bound to the same state.
- **Revision 3 needs an app that knows it.** A renderer a revision behind ignores `accent`, `persist`, `shortcuts`, badges, `count` and a toast's Undo, draws the placeholder for `secret`, `tokens`, `donut` and `gauge`, and does nothing for `download` and `capture`: give those a `fallback`. An `optionsFrom` picker is empty there, so give it `options` too. A `secret` is never cached, persisted or logged, and a `secret` field with `value` in the document is refused.
- **Revision 2 needs an app that knows it.** `timer`, `document`, `table` and `richtext` draw a placeholder in an older app: give them a `fallback` (a `text` of the same value). Rich text is never HTML: build it with `htmlToRichText` / `markdownToRichText` (TypeScript) or `html_to_richtext` / `markdown_to_richtext` (Rust), which drop scripts, styles, handlers, bad links and remote images (pass `proxyImage` to serve one from your own path).
- **Declared state**: every `set`/`bind` target is a key of `state`; names an expression reads must exist (the validator warns).
- **`repeat` needs a `key` that reads the repeat's own name** (`as`); two items with one key drop the second.
- **Paths only** (`/api/...`), `open` takes `https://` only, never put a token in an address. A write carries the renderers'
  `X-OwnWing-UI: 1` header: the extension refuses a write without it (Pomodoro's middleware).
- **Don't branch on platform.** The renderers adapt (`env.sizeClass`, `env.width` for layouts that must). If a screen can't be said in blocks,
  it is a compiled module (`ownwing-extension-ios`) or a missing block: ask for the block (`tools/agent/trees/ui.md` § Common changes).
- **Offline**: screens and their data are kept read-only per person and shown marked offline; writes need a connection and say so.
- Limits: 512 KiB a document, 5,000 blocks, 48 deep, 32 sources, 10,000 steps per expression. Revision 3: 12 tabs, 100 tokens and 50 shortcuts a document, 64 KiB of persisted state per person and extension, a download of 200 MiB.

A changed screen changes the app's listing pictures: make its listing again with `ownwing-app-listing` (they are drawn
from these documents; `checks.sh <id>` fails while they are stale). Finish with `ownwing-workflow`
(`tools/scripts/agent/checks.sh <id>`; the web renderer's own checks are `ui-web`).
