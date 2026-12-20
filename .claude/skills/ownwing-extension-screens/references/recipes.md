# Recipes

All in builders (`@ownwing/sdk/ui`); the JSON equivalents are in `packages/contracts/ui/examples/`.

## A searchable list with swipe actions (the swipes as on Pomodoro's Tasks tab)

`state: {query: ""}`, `search: {bind: "query"}`, one `data` source on the API, a `list` of `section`s, each a `repeat` over
`filter(data.x, i => contains(lower(i.title), lower(trim(state.query))))` with `key` = the item's id (`as` names it), rows with
`onTap: act.navigate(...)`, `swipe: [{label, icon: "trash", role: "destructive", action: act.confirm({... then: act.http({method: "DELETE", ...})})}]`
and `leadingSwipe` for copy/done. The empty and "nothing matches" messages go in the section `footer` as an expression.
`events` + `on: ["changed"]` keep every open screen fresh after any write (the server's `/api/ui/events` emits `changed`); `onRefresh: act.refresh()` is pull to refresh.

## A detail with actions

`detail({title, icon, fields: [{label, value, copyable, onTap}], children: [section([button(...)])]})`; the data source's URL
has the id (`data: {item: {url: "/api/items/<id>", on: ["changed"]}}`); toolbar: edit (`navigate … "sheet"`), share.
Show edit/remove only to who may (the server knows the roles when it builds the document; check again on the API).

## A form in a sheet (add and edit)

`form("item", [section([field({kind: "text", name: "title", label, required: true}), …])], {submit: {label, action: act.http({method, path, body: {title: "=trim(form.title)"}, then: [act.haptic("success"), act.back()], catch: act.toast("=coalesce(result.body.error, 'Not saved')", "error")})}})`.
`navigate(..., "sheet")` presents it. For an edit, put the current values in each field's `value` (the server fills them) and `PATCH`.

## Charts and a ring

`chart({kind: "line", data: "=data.weights", x: "=item.date", y: "=item.kg", xType: "date", a11y: {label: "Weight over time"}})`.
For totals against a goal use `progress({value: "=min(1, eaten / goal)", style: "bar"})`, a `chart({kind: "pie"})` of the parts, or
build a ring/bar from `shape`s in a `zstack`. See `packages/contracts/ui/examples/overview.json` and the `fitness-*` examples.

## A week planner (primitives only)

A 7-day `hstack` of day chips (`repeat` over `range(0, 7)` with `addDays(state.week, index)`), the events in an `absolute` with
`frame: {x: "=box.width / 7 * day", y: …, width: "=box.width / 7", height: …}`, `onDrag: {activation: "longPress", change: act.set("drag", {…}), end: act.http({...})}`.
See `packages/contracts/ui/examples/planner-week.json` and `fitness-plan.json`.

## Tabs and sections that adapt

`tabs({tabs: [{id: "today", label: "Today", icon: "sun", body: …}, …]})` (2–5; the web shows the app shell's places, the phone a tab bar).
For a wide layout: `grid({columns: "=if(env.sizeClass == 'compact', 1, 2)"})`.

## A bar across the extension (revision 3)

`"ui": {"entry": "/api/ui/home", "accessory": "/api/ui/accessory"}` in the manifest. The accessory answers with `serve(accessory({state, data, body}), {accessory: true})`:
one line, at most 52 pt. Its `body` can be `if`-guarded, so when a timer stops it draws nothing. A write (an `http` POST) on any screen refreshes it.

## Inputs: a secret, a token list, a picker that searches (revision 3)

`field({kind: "secret", name: "password", label, autocomplete: "current-password"})`, `field({kind: "tokens", name: "to", label, tokenKind: "email", suggestions})`,
`field({kind: "picker", name: "client", label, optionsFrom: {source: "clients", value: "=item.id", label: "=item.name", subtitle: "=item.city"}})`.
The secret's value is never in the document; a token list's value is `form.to`, a list of strings. See `packages/contracts/ui/examples/inputs.json`.

## Snap a receipt (revision 3)

`field({kind: "photo", name: "receipt", label, source: "camera"})` and `field({kind: "photo", name: "contract", label, scan: true, scanFormat: "pdf"})`.
`act.capture("expense.receipt")` opens the camera at once: as the `onAppear` of the screen, or from a `button("Take the photo again", act.capture("expense.receipt"), {icon: "camera"})`.

## Scan a barcode and look it up (revision 5)

```ts
screen({
  title: t.t("items.scan", "Add by barcode"),
  state: { code: null, item: null, looking: false },
  body: vstack([
    scanner({
      bind: "code", paused: "=state.code != null",
      onScan: act.http({ method: "GET", path: "='/api/items/lookup?code=' + urlEncode(event.code)", busy: "looking",
        then: act.set("item", "=result.body"), catch: act.toast(t.t("items.unknown", "Not found"), "error") }),
      fallback: field({ kind: "text", bind: "code", label: t.t("items.code", "Barcode number") }),
    }),
    button(t.t("items.again", "Scan another"), act.set({ code: null, item: null })),
  ], { spacing: "lg", padding: "md", align: "stretch" }),
});
```

The code arrives in `state.code` and as `event.code` (`event.format` says which kind); `paused` stops reading until the
person asks for another, and the same code isn't reported again while it stays in front of the camera. The `fallback`
is what an older app or a device without a camera draws. See `packages/contracts/ui/examples/scanner.json`.

## Downloads, Undo and shortcuts (revision 3)

`button("Export", act.download({path: "/api/invoices/export.csv", filename: "invoices.csv", mode: "save", stepUp: true, reason: "Export every invoice"}), {shortcut: "mod+e"})`.
Undo after a delete: `act.toast("Deleted", "info", {action: {label: "Undo", action: act.http({method: "POST", path: "/api/tasks/t1/restore"})}})`.
A key with no control: `shortcuts: [{keys: "g i", action: act.navigate("/api/ui/inbox"), label: "Go to inbox"}]` on the document.

## Rings, gauges, sparklines and counts (revision 3)

`chart({kind: "gauge", value: "=data.rings.move", arc: 360, color: "red", lineWidth: 16, height: 168, a11y: {label: "Move"}})`,
`chart({kind: "donut", data: "=data.time", x: "=item.project", y: "=item.hours", a11y: {label: "Hours by project"}})`,
`chart({kind: "line", compact: true, data: "=account.trend", y: "=item", a11y: {label: "Balance trend"}})`. A total that counts:
`text("", {count: {value: "=sum(data.invoices, i => i.amount)", format: {style: "currency", currency: "EUR"}, duration: 600}})`.
A pattern in a chart: `colors: ["accent", patternFill("stripes", "accent", {background: "accentSoft", gap: 6, width: 2})]`.

## A monogram in a row (revision 3)

`row({title: "=client.name", leading: zstack([shape({shape: "circle", fill: "accent"}), text("=upper(slice(client.name, 0, 1))", {color: "white"})])})`.

## A remembered accent (revision 3)

`screen({accent: "=state.accent", state: {accent: "blue"}, persist: {accent: "app"}, ...})`, and a picker that `act.set("accent", "indigo")`.
The choice is kept on the device for this person and extension (64 KiB at most). See `packages/contracts/ui/examples/actions.json`.

## Server side, once per extension

```ts
app.use("/api/*", signedIn);                                   // 401 JSON when signed out; writes need X-OwnWing-UI: 1 and the same origin
app.get("/api/ui/home", (c) => serve(homeScreen(t)));         // serve(): validate + application/vnd.ownwing.ui+json
app.get("/api/ui/events", /* SSE: write `event: changed` when data changes */);
app.get("*", async (c) => (await web.handle(c.req.raw, {person, locale, theme})) ?? c.notFound());   // the prebuilt web renderer at the root
```

`const web = webRenderer({dir, entry: manifest.ui.entry, app: {id, name, color}})` from `@ownwing/sdk/ui/host`; `dir` is the renderer's build
(the web renderer's build, `dist/` in `packages/sdk/react` (made by `npm run build`), copied into the image by the Dockerfile's `web` stage; `npm run web` builds it for local runs). Pomodoro's `extensions/pomodoro/src/app.ts` is the reference.
