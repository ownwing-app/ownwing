# Blocks, primitives and the document

Everything here is exact in `packages/contracts/ui/README.md` § 2–5 and `packages/contracts/ui/schema.json`; the builders
(`@ownwing/sdk/ui`) are typed from that schema, so your editor lists every property. A block is
`{"type": "<name>", …}`; every block also takes the common properties (`id`, `if`, `padding`, `width`, `height`,
`grow`, `background`, `cornerRadius`, `border`, `opacity`, `onTap`, `onLongPress`, `onDrag`, `menu`, `a11y`,
`animate`, `fallback`…).

## The document

```ts
screen({
  title: "Tasks", subtitle: "…", largeTitle: true,
  state: { query: "", showDone: false, week: "=startOfWeek(today())" },   // first values; "=…" is evaluated once on open (params, env)
  data: {
    tasks: { url: "='/api/tasks?q=' + state.query", select: "items", page: { items: "items", next: "next", param: "cursor" }, interval: 60, on: ["changed"] },
    config: { value: { goal: 2000 } },                                    // a fixed value: no request
  },
  events: { url: "/api/ui/events" },                                      // SSE; an `event:` name refreshes the sources whose `on` lists it
  search: { bind: "query", placeholder: "Search" },                       // the platform's search field -> state.query
  toolbar: [{ id: "add", label: "New", icon: "add", placement: "primary", action: act.navigate("/api/ui/new", "sheet") }],
  onAppear: act.refresh(),
  body: …,
});
```

`data.<name>` is the source's value (null while it loads); `status.<name>` is `{loading, error, more, offline, updatedAt}`.
A `url` that reads state is fetched again 250 ms after the state settles. `params` holds the query parameters of the
path that opened the screen (`navigate` to `/api/ui/tasks/new?id=3` gives `params.id`); `env` has `width`, `sizeClass`, `locale`, `timeZone`.

## Ready-made blocks

| Block | What it is, and the properties people reach for |
|---|---|
| `list([...])` | grouped rows; children are `section`s, `row`s or `repeat`s. `style` (`insetGrouped`, `plain`), `onRefresh` (pull), `onEnd` (load more) |
| `settings([...])` | a list in Apple Settings' structure (icon chips) |
| `section(children, {header, footer})` | a titled group |
| `row({...})` | `title`, `subtitle`, `value`, `icon` + `iconColor`, `image`, `badge`, `accessory` (`chevron`, `check`, `info`), `role: "destructive"`, `content`/`trailing` (blocks), `onTap`, `swipe`/`leadingSwipe` (`[{label, icon, role, tint, action, if}]`) |
| `detail({...})` | a header (`title`, `subtitle`, `icon`/`image`) over `fields: [{label, value, copyable, onTap, if}]`, then `children` (sections, buttons) |
| `form(id, children, {submit})` | `submit: {label, action}`; children are `section`s of `field`s. Values are in `form.<name>`; the field's `required`, `min`, `max`, `minLength`, `maxLength`, `validate: "=if(…, 'message', null)"` run first |
| `field({kind, label, name})` | kinds: `text`, `multiline`, `email`, `url`, `phone`, `number`, `stepper`, `slider`, `toggle`, `picker` (`options: [{value, label}]`, `pickerStyle`), `date`, `time`, `datetime`, `color`, `file`, `photo`. In a form `name`; outside one `bind: "state.path"` |
| `button(label, action, {style, icon, iconOnly})` | styles `primary`, `secondary`, `plain`, `destructive`, `link` |
| `menuButton({label, items})` | a popover/menu of `{label, icon, role, action, if}` items |
| `tabs({tabs: [{id, label, icon, body}], bind})` | 2–5 tabs |
| `segmented({bind, options})` | a segmented control writing `state.<bind>` |
| `chart({kind, data, x, y, series, ...})` | `line`, `bar`, `area`, `pie`; `data` an expression giving a list; `x`, `y` expressions on `item`; `xType: "date"`, `yFormat`, `stacked`, `colors`, `legend`, `height` |
| `map({pins, lat, lon, title, onPin})` | pins on the install's map |
| `media({kind, src})` | an image, video, audio or file |
| `empty({title, icon, message, button})` | the empty state; the icon also picks the bird's scene (`packages/contracts/ui/scenes.json`) |
| `sheet({presented, body, onDismiss})` | a modal (`presented` an expression on state; `onDismiss` must make it false) |
| `alert({presented, title, onDismiss, buttons})` | a dialog |
| `progress({value, style})` | a spinner (no value) or a bar (`value` 0–1) |

## Revision 2: timer, document, table, richtext, gradients

| Builder | What |
|---|---|
| `timer({since \| until, running, base, format, style})` | ticks on the device each second, independent of data. `since` (or `until` for a countdown) an epoch-ms number or an ISO instant (an expression is fine); `running` (true) false shows `base` (count up: ms already counted; countdown: ms left); `format` `auto` `hms` `hm` `ms` `compact`. Give it `a11y.label`; screen readers read it on focus, not at each tick |
| `documentView({src, kind, title, height, page, toolbar})` | a PDF (`kind: "pdf"`) or image inside the page, fetched from `src` (an extension path) with the person's token; `height: "fit"` or points; `page: "page"` binds the current page; `toolbar: {zoom, pages, download, share, print}` or `false`. Up to 25 MiB and 500 pages; never cached offline |
| `table({rows, key, columns, sort, selection, selected, rowActions, footer, empty, compact, density, id})` | `rows` and `key` expressions on `item`; columns `{id, title, value, format: "number" \| "currency" \| "date" \| "datetime" \| "percent" \| "duration", currency, width, sortable, sortValue}`; `sort: "sort"` a state path `{by, dir}`; `selection` + `selected` (a list of keys) **or** `onRowTap`, never both; `footer: {label, cells: {id: "=sum(rows, r => r.amount)"}}` (`rows` is the list); `compact` a `row` shown instead of the table under 600 pt. Give it an `id` so column widths are remembered |
| `richtext({content})` | `content` a literal document or an expression giving one. Convert HTML or Markdown with `htmlToRichText(html, {proxyImage})` / `markdownToRichText(md)`. Inside a literal `content`, `=` is just text |
| `linearGradient(angle, [stop("accent", 0), stop("indigo", 1)])`, `radialGradient(stops, {center, radius})` | a fill for any `background`, a `shape`/`path` `fill`, a chart's `colors`; tokens follow light and dark; text on a gradient takes the ink that reads best (`ink` tokens only) |

Helpers: `formatDuration(ms, 'auto' \| 'hms' \| 'hm' \| 'ms' \| 'compact')`, `durationSince(t)`.

## Revision 3: accessory, inputs, charts, rows, counts

| Builder | What |
|---|---|
| `accessory({state, data, events, body})` | the manifest's `ui.accessory` document (`serve(…, {accessory: true})`): one line, at most 52 pt tall, on every screen of the extension; no title, toolbar, search, `persist`, `shortcuts` or `accent` |
| `field({kind: "secret", name, label, autocomplete})` | masked with show/hide; `autocomplete` `new-password` (default), `current-password`, `one-time-code`, `off`; never cached, persisted or logged |
| `field({kind: "tokens", name, tokenKind, suggestions, maxItems})` | a list of strings typed with Enter, comma (or space for `email`); `tokenKind` `text`, `email`, `url`; the value is a list of strings |
| `field({kind: "photo", source, scan, scanFormat})` | `source` `any` (default), `camera` or `library`; `scan: true` the document scanner, `scanFormat` `pdf` (default) or `jpeg` |
| `field({kind: "picker", searchable, optionsFrom})` | `optionsFrom: {source, value, label, subtitle, icon}` takes the options from a declared source instead of `options`; searchable above 12 |
| `act.capture(field)` | opens a photo field's camera or scanner at once (`"form.name"` or its `bind`); allowed in `onAppear` |
| `act.download({path, method, body, filename, mode, stepUp, reason, progress, then, catch})` | fetches a file and hands it to the person: `mode` `save` (default) or `share`; `progress` a state path, 0 to 1, then null |
| `act.toast(message, style, {action, duration})` | `action: {label, action}` is one button (Undo) that runs its action and closes the toast; `duration` 2,000–10,000 ms (default 4,000, 6,000 with an action) |
| `act.http({…, progress})` | with `encoding: "multipart"`, a state path set from 0 to 1 while the body is sent, then null |
| `chart({kind: "donut", innerRadius, centerText})` | a pie with a hole; `innerRadius` 0–0.9 (default 0.6) |
| `chart({kind: "gauge", value, min, max, arc, color, lineWidth, label, centerText})` | one value on an arc: `arc` 180 (default), 270 or 360 (a ring); `height` is the diameter (160) |
| `chart({…, compact: true})` | no axes, grid, legend or padding: sparklines in rows and tiles; give it `a11y.label` |
| `path({d})` with `A` | arc commands `A rx ry rotation large-arc sweep x y` (and relative `a`) |
| `patternFill(kind, color, {background, angle, gap, width})` | `kind` `stripes`, `dots` or `grid`; a fill for a background, a shape or path, or a chart's `colors`; `gap` 2–64 (default 6), `angle` 45 |
| `row({leading})` | a block where the `icon` or `image` goes, at most 40 × 40 pt; one wins: `leading`, then `image`, then `icon` |
| `text(text, {count: {value, format, duration}})` | counts from the old number to the new over `duration` ms (default 600, 0–2,000); `text` is ignored when `count` is set |
| `screen({accent, persist, shortcuts})` | `accent` replaces the `accent` token on the screen and its sheets; `persist` maps state keys to `"screen"` or `"app"` (kept on the device); `shortcuts`: `[{keys, action, label, if}]` |
| `button(label, action, {shortcut})`, toolbar items `{badge, shortcut}` | a shortcut such as `"mod+shift+i"`, or a chord such as `"g i"`; `badge` a number, `true` (a dot) or up to 3 characters |
| `tabs({tabs})` | up to 12 tabs; a phone shows four and a More tab |

Helpers: `sqrt`, `sin`, `cos`, `atan2`, `pi()`, `parseNumber(text, decimal?)`, `parseDuration(text)` (milliseconds), `urlEncode(text)`, and `env.decimal`; `packages/contracts/ui/helpers.json` lists every helper.

## Revision 5: the live barcode scanner

| Builder | What |
|---|---|
| `scanner({formats, bind, onScan, paused, torch, hint, fallback})` (Rust `scanner()`) | the camera drawn in the screen (default 280 tall, full width), reading barcodes as it sees them (README § 4.13). `formats` 1–13 of `ean13`, `ean8`, `upca`, `upce` (the default: product codes), `code128`, `code39`, `code93`, `itf`, `codabar`, `qr`, `dataMatrix`, `pdf417`, `aztec`; `bind` a state path set to the code (a string); `onScan` runs with `event.code` and `event.format`; `paused` an expression (`"=state.code != null"`: stop at the first code until the person asks for another); `torch` false hides the torch button; `hint` one line over the preview |

A code is reported once while it stays in view, product codes only with a valid check digit (`normalizeBarcode` in
`@ownwing/sdk/ui`; an EAN-13 starting with 0 comes as the UPC-A when `formats` has `upca`). Always give it a
`fallback`, a text field bound to the same state: an app before revision 5 draws it, and so does a device without a
camera or a person who refused it (the validator warns without one). For a full-screen scanner, put it alone in a
screen opened with `navigate` `present: "fullScreen"`. Example: `packages/contracts/ui/examples/scanner.json`.

## Primitives

| Block | Notes |
|---|---|
| `vstack(children, {spacing, align})`, `hstack(...)` | `align`: `start`/`center`/`end`/`stretch` (vstack), `top`/`center`/`bottom`/`baseline` (hstack). `grow` on a child shares leftover space; `spacer()` pushes |
| `zstack`, `overlay` | layers (the first child of `overlay` sizes it) |
| `grid(children, {columns, spacing})` | `columns` 1–24 or `"adaptive"` with `minColumnWidth`; `span` on a child |
| `scroll(children, {axis, paged, lazy})` | a body that isn't a `list`, `form`, `tabs` or `scroll` is wrapped in one |
| `absolute(children, {width, height})` | children placed by `frame: {x, y, width, height}`; `box.width`/`box.height` are its size, so frames can be fractions of it (a week's columns: `box.width / 7`); the base of planners, timelines, custom charts |
| `text(text, {style, weight, color, lines, align})` | styles `largeTitle` … `caption2`; `monospacedDigits` for numbers |
| `icon(name, {size, color})` | a name from `packages/contracts/ui/icons.json` (113 glyphs; the SF Symbol on iPhone, Material on Android and web) |
| `image({src, alt})` | a path on the extension, drawn with the person's session |
| `shape({shape, fill, stroke})` | `rect`, `rounded`, `circle`, `capsule`: rings, dots, bars, chips; `fill` may be a gradient |
| `path({d, viewBox, fill, stroke})` | SVG commands `M L H V C Q Z` (no arcs) scaled to the frame |
| `repeat({items, key, as, template})` | one block per item; also builds **inside** a parent's `children` (a `section`, a `grid`) |
| `when(cond, then, else?)`, `switchOn(value, cases)` | conditional blocks (`if`/`switch` in JSON); any block also takes `if: "=expr"` |

Layout: a block is its content's size unless `width`/`height` say a number or `"fill"`; `maxWidth: "readable"` is 680 pt.
`start`/`end` flip in right-to-left; spaces are tokens (`xxs`…`xxl`) or numbers of points.

## Colours, text, icons

Tokens: `accent`, `accentSoft`, `ink`, `ink2`, `ink3`, `canvas`, `surface`, `surface2`, `surface3`, `line`, `primary`, `danger`,
`success`, `warning`, and Apple's system colours (`red`, `orange`, `yellow`, `green`, `mint`, `teal`, `cyan`, `blue`, `indigo`,
`purple`, `pink`, `brown`, `gray`); `accent` is the extension's launcher colour. The apps own light/dark; never branch on it.

## Gestures

`onTap`, `onLongPress`, `onDrag: {start, change, end, cancel, axis, activation}`, `onPinch`, `menu`. In an action list the
`event` has `{x, y}` (in the nearest `absolute`'s coordinates), `{dx, dy}`, `{vx, vy}`, `{scale}`. A drag inside a scroll on its axis starts
after a long press. Offer another way to do what a drag does (a menu, a sheet).
