import { describe, expect, it } from "vitest";
import { act, accessory, button, chart, field, form, patternFill, screen, text, vstack, validateAccessory, validateDocument, assertValidAccessory, serve, SPEC_REVISION } from "../src/ui/index.js";

// revision 3's validator rules (packages/contracts/ui/README.md § 14)
const doc = (body: unknown, extra: Record<string, unknown> = {}) => ({ version: 1, body, ...extra });
const msgs = (v: { errors: { message: string }[] }) => v.errors.map((e) => e.message).join("\n");
const warns = (v: { warnings: { message: string }[] }) => v.warnings.map((e) => e.message).join("\n");
const t = text("x");

describe("revision 3: errors", () => {
  const bad: [string, unknown, string][] = [
    ["a gauge without a value", doc({ type: "chart", kind: "gauge", a11y: { label: "g" } }), "needs value"],
    ["a gauge whose min isn't below its max", doc({ type: "chart", kind: "gauge", value: "=1", min: 5, max: 5, a11y: { label: "g" } }), "min is below its max"],
    ["a gauge with a min above the default max", doc({ type: "chart", kind: "gauge", value: "=1", min: 2, a11y: { label: "g" } }), "min is below its max"],
    ["a line chart without data", doc({ type: "chart", kind: "line", y: "=1", a11y: { label: "g" } }), "needs data"],
    ["a gauge with an arc of 200", doc({ type: "chart", kind: "gauge", value: "=1", arc: 200 }), "must be one of 180, 270, 360"],
    ["a donut with a hole of 0.95", doc({ type: "chart", kind: "donut", data: "=[]", y: "=1", innerRadius: 0.95 }), "above 0.9"],
    ["a pattern gap of 1", doc({ type: "shape", shape: "rect", fill: patternFill("stripes", "accent", { gap: 1 }) }), "below 2"],
    ["a pattern gap of 65", doc({ type: "shape", shape: "rect", fill: patternFill("stripes", "accent", { gap: 65 }) }), "above 64"],
    ["a pattern width above its gap", doc({ type: "shape", shape: "rect", fill: patternFill("stripes", "accent", { gap: 4, width: 5 }) }), "at most its gap (4)"],
    ["a pattern width above the default gap", doc({ type: "vstack", background: patternFill("grid", "accent", { width: 7 }) }), "at most its gap (6)"],
    ["a chart colour that is a bad pattern", doc({ type: "chart", kind: "bar", data: "=[]", y: "=1", colors: [patternFill("stripes", "accent", { gap: 4, width: 9 })], a11y: { label: "c" } }), "at most its gap"],
    ["a pattern of an unknown kind", doc({ type: "shape", shape: "rect", fill: { pattern: { kind: "waves", color: "red" } } }), "must be one of"],
    ["tabs with 13 entries", doc({ type: "tabs", tabs: Array.from({ length: 13 }, (_, i) => ({ id: `t${i}`, label: "T", icon: "home", body: t })) }), "more than 12"],
    ["tabs with 1 entry", doc({ type: "tabs", tabs: [{ id: "a", label: "A", icon: "home", body: t }] }), "fewer than 2"],
    ["a tokens field with maxItems 0", doc({ type: "field", kind: "tokens", label: "To", bind: "x", maxItems: 0 }, { state: { x: [] } }), "below 1"],
    ["a tokens field with maxItems 101", doc({ type: "field", kind: "tokens", label: "To", bind: "x", maxItems: 101 }, { state: { x: [] } }), "above 100"],
    ["a picker with neither options nor optionsFrom", doc({ type: "field", kind: "picker", label: "P", bind: "x" }, { state: { x: "" } }), "needs options or optionsFrom"],
    ["a picker with both", doc({ type: "field", kind: "picker", label: "P", bind: "x", options: [], optionsFrom: { source: "s", value: "=item.id", label: "=item.n" } }, { state: { x: "" }, data: { s: { value: [] } } }), "not both"],
    ["a picker whose optionsFrom names no source", doc({ type: "field", kind: "picker", label: "P", bind: "x", optionsFrom: { source: "nope", value: "=item.id", label: "=item.n" } }, { state: { x: "" } }), "no data source named nope"],
    ["a toast shorter than 2 s", doc(button("Go", { do: "toast", message: "x", duration: 1000 })), "below 2000"],
    ["a toast longer than 10 s", doc(button("Go", { do: "toast", message: "x", duration: 10001 })), "above 10000"],
    ["a toast action without a label", doc(button("Go", { do: "toast", message: "x", action: { action: act.back() } } as never)), "needs label"],
    ["a path with a bad command", doc({ type: "path", d: "M0 0 X1 1", viewBox: [10, 10] }), "unknown command"],
    ["a path arc missing numbers", doc({ type: "path", d: "M0 0 A5 5 0 0 1 10", viewBox: [10, 10] }), "bad number"],
    ["a path arc with a flag of 2", doc({ type: "path", d: "M0 0 A5 5 0 2 1 10 10", viewBox: [10, 10] }), "bad arc flag"],
    ["a path that doesn't start with M", doc({ type: "path", d: "L0 0", viewBox: [10, 10] }), "must start with M"],
    ["a shortcut that is refused", doc(button("Go", act.back(), { shortcut: "mod+c" })), "refused"],
    ["a shortcut that isn't one", doc(button("Go", act.back(), { shortcut: "mod+" })), "refused"],
    ["a shortcut twice", doc(vstack([button("A", act.back(), { shortcut: "mod+k" }), button("B", act.back(), { shortcut: "Mod+K" })])), "also at"],
    ["a shortcut twice between a button and the document", doc(button("A", act.back(), { shortcut: "mod+k" }), { shortcuts: [{ keys: "mod+k", action: act.back(), label: "Back" }] }), "also at"],
    ["a refused document shortcut", doc(t, { shortcuts: [{ keys: "escape", action: act.back(), label: "Close" }] }), "refused"],
    ["a toolbar item with a refused shortcut", doc(t, { toolbar: [{ label: "Go", action: act.back(), shortcut: "f5" }] }), "refused"],
    ["a menu item with a bad shortcut", doc(t, { toolbar: [{ label: "More", menu: [{ label: "Go", action: act.back(), shortcut: "cmd+k" }] }] }), "refused"],
    ["a persist key the state doesn't declare", doc(t, { persist: { accent: "app" } }), "doesn't declare"],
    ["a persist scope that isn't one", doc(t, { state: { a: 1 }, persist: { a: "device" } }), "must be one of"],
    ["a persisted key bound to a secret field", doc(field({ kind: "secret", label: "Key", bind: "key" }), { state: { key: "" }, persist: { key: "screen" } }), "never persisted"],
    ["capture of a field that isn't there", doc(button("Snap", act.capture("receipt.photo"))), "names no photo field"],
    ["capture of a field that isn't a photo", doc(form("receipt", [field({ kind: "text", label: "N", name: "photo" }), button("Snap", act.capture("receipt.photo"))])), "names no photo field"],
    ["a toolbar badge of four characters", doc(t, { toolbar: [{ label: "Inbox", action: act.back(), badge: "1234" }] }), "isn't"],
    ["a count without a value", doc({ type: "text", text: "0", count: {} }), "needs value"],
    ["a count duration of 3000", doc({ type: "text", text: "0", count: { value: "=1", duration: 3000 } }), "above 2000"],
    ["a download without a path", doc(button("Get", { do: "download" } as never)), "needs path"],
    ["a download with a bad mode", doc(button("Get", { do: "download", path: "/api/x", mode: "open" } as never)), "must be one of"],
    ["a secret field with autocomplete 'email'", doc(field({ kind: "secret", label: "K", bind: "k", autocomplete: "email" as never }), { state: { k: "" } }), "must be one of"],
    ["a photo field with source 'gallery'", doc(field({ kind: "photo", label: "P", name: "p", source: "gallery" as never })), "must be one of"],
    ["a document request without a path", doc({ type: "document", src: { method: "POST" }, kind: "pdf", title: "T" }), "isn't"],
    ["an accent that isn't a colour", doc(t, { accent: "fuchsia" }), "isn't"],
  ];
  for (const [what, d, message] of bad) {
    it(what, () => {
      const v = validateDocument(d);
      expect(v.ok, JSON.stringify(v)).toBe(false);
      expect(msgs(v)).toContain(message);
    });
  }
});

describe("revision 3: what validates, with no warnings", () => {
  const good: [string, unknown][] = [
    ["a gauge", doc({ type: "chart", kind: "gauge", value: "=0.4", arc: 270, color: "accent", lineWidth: 10, label: "Used", centerText: "40%", a11y: { label: "40% used" } })],
    ["a gauge with expressions for min and max", doc({ type: "chart", kind: "gauge", value: "=1", min: "=0", max: "=state.m", a11y: { label: "g" } }, { state: { m: 5 } })],
    ["a donut", doc({ type: "chart", kind: "donut", data: "=[{v: 1}]", y: "=item.v", innerRadius: 0.5, centerText: "1", a11y: { label: "d" } })],
    ["a compact sparkline", doc({ type: "chart", kind: "line", data: "=[1]", y: "=item", compact: true, a11y: { label: "trend" } })],
    ["every pattern", doc({ type: "vstack", children: [{ type: "shape", shape: "rect", fill: patternFill("stripes", "accent", { angle: 45, gap: 6, width: 1.5, background: "surface" }) }, { type: "shape", shape: "rect", fill: patternFill("dots", "ink2") }, { type: "shape", shape: "rect", fill: patternFill("grid", "#00000040", { gap: 2, width: 2 }) }, { type: "chart", kind: "bar", data: "=[]", y: "=1", colors: [patternFill("stripes", "accent")], a11y: { label: "c" } }] })],
    ["a pattern whose colour is an expression", doc({ type: "shape", shape: "rect", fill: { pattern: { kind: "stripes", color: "=state.c", gap: 3, width: 3 } } }, { state: { c: "red" } })],
    ["twelve tabs", doc({ type: "tabs", tabs: Array.from({ length: 12 }, (_, i) => ({ id: `t${i}`, label: "T", icon: "home", body: t })) })],
    ["tokens with suggestions", doc({ type: "field", kind: "tokens", label: "To", bind: "to", tokenKind: "email", maxItems: 20, suggestions: [{ value: "a@example.com", label: "Ada" }] }, { state: { to: [] } })],
    ["a searchable picker over a source", doc({ type: "field", kind: "picker", label: "Client", bind: "c", search: "q", searchable: true, optionsFrom: { source: "clients", value: "=item.id", label: "=item.name", subtitle: "=item.city", icon: "=item.icon" } }, { state: { c: "", q: "" }, data: { clients: { url: "=\"/api/clients?q=\" + urlEncode(state.q)" } } })],
    ["a photo field that scans, and a capture of it", doc(form("receipt", [field({ kind: "photo", label: "Receipt", name: "photo", source: "camera", scan: true, scanFormat: "pdf" }), button("Snap", act.capture("receipt.photo"))]))],
    ["a capture by bind path, in onAppear", doc(field({ kind: "photo", label: "P", bind: "photos" }), { state: { photos: [] }, onAppear: act.capture("photos") })],
    ["a secret field", doc(field({ kind: "secret", label: "Token", bind: "tok", autocomplete: "current-password", maxLength: 80 }), { state: { tok: "" } })],
    ["a toast with Undo", doc(button("Del", act.toast("Deleted", "info", { duration: 6000, action: { label: "Undo", action: act.http({ path: "/api/undo" }) } })))],
    ["a download with progress", doc(button("Get", act.download({ path: "/api/x", mode: "share", filename: "x.csv", stepUp: true, reason: "Export", progress: "p", then: act.toast("Done") })), { state: { p: null } })],
    ["an upload with progress", doc(button("Up", act.http({ path: "/api/up", encoding: "multipart", body: {}, progress: "p" })), { state: { p: null } })],
    ["a document request with a step-up", doc({ type: "document", src: { path: "/api/preview", method: "POST", body: { a: "=state.a" } }, stepUp: true, reason: "Preview", kind: "pdf", title: "Preview" }, { state: { a: 1 } })],
    ["a row with a leading monogram", doc({ type: "row", title: "Ada", leading: { type: "zstack", children: [{ type: "shape", shape: "circle", fill: "accentSoft" }, { type: "text", text: "A" }] } })],
    ["text that counts", doc({ type: "text", text: "=str(state.n)", count: { value: "=state.n", format: { style: "currency", currency: "EUR" }, duration: 800 }, monospacedDigits: true }, { state: { n: 3 } })],
    ["a screen with an accent, persisted", doc(t, { state: { accent: "blue" }, accent: "=state.accent", persist: { accent: "app" } })],
    ["shortcuts everywhere", doc(vstack([button("New", act.back(), { shortcut: "mod+n+x".replace("+n+x", "+j") })]), { toolbar: [{ id: "i", label: "Inbox", icon: "mail", badge: 3, action: act.back(), shortcut: "mod+shift+k" }, { label: "More", menu: [{ label: "Go", action: act.back(), shortcut: "g i" }] }], shortcuts: [{ keys: "mod+slash", action: act.back(), label: "Help" }] })],
    ["a toolbar badge as a dot, text or none", doc(t, { toolbar: [{ label: "A", action: act.back(), badge: true }, { label: "B", action: act.back(), badge: "new" }, { label: "C", action: act.back(), badge: null }, { label: "D", action: act.back(), badge: "=state.n" }], state: { n: 1 } })],
    ["a path with arcs, relative and absolute", doc({ type: "path", d: "M10 80 A 45 45, 0, 0, 0, 125 125 L 125 80 Z m 5 5 a5 5 0 1 1 10 0 a5 5 0 1 1-10 0z", viewBox: [200, 200], stroke: "accent" })],
    ["a path with compact arc flags", doc({ type: "path", d: "M0 0a1 1 0 01.5.5", viewBox: [10, 10], stroke: "ink" })],
  ];
  for (const [what, d] of good) {
    it(what, () => {
      const v = validateDocument(d);
      expect(v.errors, JSON.stringify(v)).toEqual([]);
      expect(v.warnings).toEqual([]);
    });
  }
});

describe("revision 3: warnings", () => {
  const warn: [string, unknown, string][] = [
    ["a donut without a label", doc({ type: "chart", kind: "donut", data: "=[]", y: "=1" }), "a11y.label"],
    ["a gauge without a label", doc({ type: "chart", kind: "gauge", value: "=1" }), "a11y.label"],
    ["a compact chart without a label", doc({ type: "chart", kind: "line", data: "=[]", y: "=1", compact: true }), "a11y.label"],
    ["a secret field with a value in the document", doc(field({ kind: "secret", label: "K", bind: "k", value: "hunter2" }), { state: { k: "" } }), "travel in the screen document"],
    ["a progress path the state doesn't declare", doc(button("Get", act.download({ path: "/api/x", progress: "pct" }))), "doesn't declare"],
    ["an upload progress path the state doesn't declare", doc(button("Up", act.http({ path: "/api/x", progress: "pct" }))), "doesn't declare"],
    ["a single-key shortcut beside a search", doc(button("Go", act.back(), { shortcut: "g" }), { state: { q: "" }, search: { bind: "q" } }), "single key"],
    ["a single-key shortcut beside a text field", doc(vstack([field({ kind: "text", label: "N", bind: "n" }), button("Go", act.back(), { shortcut: "shift+k" })]), { state: { n: "" } }), "single key"],
    ["a chord starting with a bare key beside a text field", doc(field({ kind: "secret", label: "N", bind: "n" }), { state: { n: "" }, shortcuts: [{ keys: "g i", action: act.back(), label: "Inbox" }] }), "single key"],
    ["a picker's search state that isn't declared", doc({ type: "field", kind: "picker", label: "P", bind: "p", search: "q", optionsFrom: { source: "s", value: "=item.i", label: "=item.n" } }, { state: { p: "" }, data: { s: { value: [] } } }), "doesn't declare"],
  ];
  for (const [what, d, message] of warn) {
    it(what, () => {
      const v = validateDocument(d);
      expect(v.errors, JSON.stringify(v)).toEqual([]);
      expect(warns(v)).toContain(message);
    });
  }
  it("doesn't warn about a bare shortcut on a screen with no text input", () => {
    expect(validateDocument(doc(button("Go", act.back(), { shortcut: "g" }))).warnings).toEqual([]);
  });
});

describe("the accessory", () => {
  const body = { type: "if", cond: "=data.t.running", then: vstack([text("Timer"), { type: "timer", since: "=data.t.start", running: true, format: "hms" }, button("Stop", act.http({ path: "/api/timer/stop", refresh: true }), { style: "plain" })]) };
  const ok = accessory({ data: { t: { url: "/api/timer", on: ["timer"], interval: 30 } }, events: { url: "/api/ui/events" }, body: body as never });
  it("validates as one", () => {
    expect(validateAccessory(ok)).toEqual({ ok: true, errors: [], warnings: [] });
    expect(assertValidAccessory(ok)).toBe(ok);
  });
  for (const key of ["title", "subtitle", "largeTitle", "toolbar", "search", "persist", "shortcuts", "accent"]) {
    it(`refuses ${key}`, () => {
      const v = validateAccessory({ ...ok, [key]: key === "toolbar" || key === "shortcuts" ? [] : key === "persist" ? {} : key === "search" ? { bind: "q" } : key === "largeTitle" ? true : key === "accent" ? "blue" : "x" });
      expect(v.ok).toBe(false);
      expect(msgs(v)).toContain("isn't a property here");
    });
  }
  it("is still a plain screen to the screen validator", () => {
    expect(validateDocument(ok).ok).toBe(true);
    expect(validateAccessory(screen({ title: "T", body: text("x") })).ok).toBe(false);
  });
  it("serves with the accessory flag and refuses a screen's keys", async () => {
    const r = serve(ok, { accessory: true });
    expect(r.headers.get("Content-Type")).toBe("application/vnd.ownwing.ui+json");
    expect(() => serve(screen({ title: "T", body: text("x") }), { accessory: true })).toThrow("isn't a property here");
  });
  it("says its revision", () => expect(SPEC_REVISION).toBe(3));
  it("builders: chart is not required to carry data", () => {
    expect(validateDocument(doc(chart({ kind: "gauge", value: "=1", a11y: { label: "g" } }))).ok).toBe(true);
  });
});
