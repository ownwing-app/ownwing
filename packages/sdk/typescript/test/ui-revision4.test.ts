import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
import { describe, expect, it, vi } from "vitest";
import { act, assertValidLive, live, ringFraction, screen, serveLive, text, timer, validateDocument, validateLive, vstack, type LiveDocument, type RingSpec } from "../src/ui/index.js";
import { RENDERER_CSP, webRenderer } from "../src/ui/host.js";

// revision 4 (packages/contracts/ui/README.md § 2.2, § 2.3, § 4.5, § 4.7): the timer ring, the live document, ambient screens
const contracts = (rel: string) => readFileSync(new URL(`../../../contracts/ui/${rel}`, import.meta.url), "utf8");
const doc = (body: unknown, extra: Record<string, unknown> = {}) => ({ version: 1, body, ...extra });
const msgs = (v: { errors: { message: string }[] }) => v.errors.map((e) => e.message).join("\n");
const warns = (v: { warnings: { message: string }[] }) => v.warnings.map((e) => e.message).join("\n");

interface RingCase { name: string; spec: Omit<RingSpec, "total" | "show">; total: number | null; show?: "remaining" | "elapsed"; now: number; expect: number }
const vectors = JSON.parse(contracts("vectors.json")) as { timers: { ring: { cases: RingCase[] } } };

describe("timers.ring in packages/contracts/ui/vectors.json", () => {
  it("has at least 12 cases, with both shows", () => {
    expect(vectors.timers.ring.cases.length).toBeGreaterThanOrEqual(12);
    expect(new Set(vectors.timers.ring.cases.map((c) => c.show ?? "remaining"))).toEqual(new Set(["remaining", "elapsed"]));
  });
  for (const c of vectors.timers.ring.cases) {
    it(c.name, () => expect(ringFraction({ ...c.spec, total: c.total, show: c.show }, c.now)).toBeCloseTo(c.expect, 9));
  }
  it("always stays between 0 and 1", () => {
    for (const c of vectors.timers.ring.cases) {
      for (const show of ["remaining", "elapsed"] as const) {
        const f = ringFraction({ ...c.spec, total: c.total, show }, c.now);
        expect(f).toBeGreaterThanOrEqual(0);
        expect(f).toBeLessThanOrEqual(1);
      }
    }
  });
});

describe("the live document", () => {
  const example = JSON.parse(contracts("examples/live/live.json")) as LiveDocument;
  const schema = JSON.parse(contracts("live.schema.json"));
  const ajv = new Ajv2020({ strict: false, allErrors: true, unicodeRegExp: true });
  const check = ajv.compile(schema);

  it("the example validates, with this validator and with Ajv", () => {
    const v = validateLive(example);
    expect(v.errors).toEqual([]);
    expect(v.warnings).toEqual([]);
    expect(check(example), JSON.stringify(check.errors?.slice(0, 3))).toBe(true);
  });
  it("names only icons of icons.json", () => {
    const icons = Object.keys((JSON.parse(contracts("icons.json")) as { icons: object }).icons).sort();
    expect((schema.properties.activity.anyOf[0].properties.icon.enum as string[]).slice().sort()).toEqual(icons);
  });
  it("accepts nothing running, a minimal activity and text that starts with =", () => {
    expect(validateLive({ version: 1 }).ok).toBe(true);
    expect(validateLive({ version: 1, activity: null }).ok).toBe(true);
    expect(validateLive({ version: 1, activity: { id: "a", title: "=1 + 1", subtitle: "=state.x" }, alerts: [{ id: "x", at: 1, title: "=hi" }] }).ok).toBe(true);
  });

  const act1 = (extra: Record<string, unknown>) => ({ version: 1, activity: { id: "a", title: "T", ...extra } });
  const bad: [string, unknown, string][] = [
    ["not an object", [], "is an object"],
    ["no version", {}, "version is 1"],
    ["a newer version", { version: 2 }, "newer version"],
    ["an unknown key", { version: 1, extra: 1 }, "no property extra"],
    ["a string refreshAt", { version: 1, refreshAt: "soon" }, "isn't a number"],
    ["an activity that is a string", { version: 1, activity: "x" }, "an object, or null"],
    ["an activity without an id", { version: 1, activity: { title: "T" } }, "is required"],
    ["an id that is not a name", act1({ id: "1a" }), "a name of letters"],
    ["no title", { version: 1, activity: { id: "a" } }, "is required"],
    ["a title of 81 characters", act1({ title: "x".repeat(81) }), "longer than 80"],
    ["a subtitle of 121 characters", act1({ subtitle: "x".repeat(121) }), "longer than 120"],
    ["an unknown icon", act1({ icon: "nope" }), "isn't an icon"],
    ["a colour that isn't #RRGGBB", act1({ color: "#FFF" }), "#RRGGBB"],
    ["a colour token", act1({ color: "accent" }), "#RRGGBB"],
    ["a timer with since and until", act1({ timer: { since: 1, until: 2 } }), "exactly one"],
    ["a timer with neither", act1({ timer: { running: true } }), "exactly one"],
    ["a timer with a string instant", act1({ timer: { until: "2026-01-01T00:00:00Z" } }), "isn't a number"],
    ["a timer with a string running", act1({ timer: { until: 1, running: "yes" } }), "true or false"],
    ["a timer with a total that isn't a number", act1({ timer: { until: 1, total: "x" } }), "isn't a number"],
    ["four controls", act1({ actions: [1, 2, 3, 4].map((i) => ({ id: `a${i}`, label: "L", path: "/x" })) }), "more than 3"],
    ["a control without a label", act1({ actions: [{ id: "a", path: "/x" }] }), "label"],
    ["a control without a path", act1({ actions: [{ id: "a", label: "L" }] }), "path"],
    ["a control path that isn't one", act1({ actions: [{ id: "a", label: "L", path: "api/x" }] }), "starting with /"],
    ["a control with a GET", act1({ actions: [{ id: "a", label: "L", path: "/x", method: "GET" }] }), "POST, PUT, PATCH or DELETE"],
    ["a control with an unknown icon", act1({ actions: [{ id: "a", label: "L", path: "/x", icon: "nope" }] }), "isn't an icon"],
    ["two controls with one id", act1({ actions: [{ id: "a", label: "L", path: "/x" }, { id: "a", label: "M", path: "/y" }] }), "used twice"],
    ["an open that isn't a path", act1({ open: "https://x.example.com" }), "starting with /"],
    ["an unknown sound", act1({ sound: "rain" }), "white, pink, brown, tick or null"],
    ["a volume of 2", act1({ volume: 2 }), "0 to 1"],
    ["an activity over 4096 bytes", act1({ subtitle: "x".repeat(100), actions: Array.from({ length: 3 }, (_, i) => ({ id: `a${i}`, label: "L", path: "/x", body: { pad: "y".repeat(1500) } })) }), "4096 bytes"],
    ["17 alerts", { version: 1, alerts: Array.from({ length: 17 }, (_, i) => ({ id: `a${i}`, at: 1, title: "T" })) }, "more than 16"],
    ["an alert without a time", { version: 1, alerts: [{ id: "a", title: "T" }] }, "epoch milliseconds"],
    ["an alert with a string time", { version: 1, alerts: [{ id: "a", at: "now", title: "T" }] }, "epoch milliseconds"],
    ["an alert without a title", { version: 1, alerts: [{ id: "a", at: 1 }] }, "is required"],
    ["an alert without an id", { version: 1, alerts: [{ at: 1, title: "T" }] }, "letters, digits"],
    ["two alerts with one id", { version: 1, alerts: [{ id: "a", at: 1, title: "T" }, { id: "a", at: 2, title: "U" }] }, "used twice"],
    ["an alert sound that isn't true or false", { version: 1, alerts: [{ id: "a", at: 1, title: "T", sound: "ding" }] }, "true or false"],
  ];
  for (const [name, d, why] of bad) {
    it(`refuses ${name}`, () => {
      const v = validateLive(d);
      expect(v.ok, name).toBe(false);
      expect(msgs(v)).toContain(why);
    });
  }
  it("warns about an alert that asks for controls the activity doesn't have", () => {
    const v = validateLive({ version: 1, alerts: [{ id: "a", at: 1, title: "T", actions: true }] });
    expect(v.ok).toBe(true);
    expect(warns(v)).toContain("controls");
  });

  it("builders: live() and serveLive() answer a valid document and a 500 for an invalid one", async () => {
    const d = live({ activity: { id: "r", title: "Focus", timer: { until: 5, running: true } }, refreshAt: 5 });
    expect(d.version).toBe(1);
    expect(assertValidLive(d)).toBe(d);
    const ok = serveLive(d);
    expect(ok.status).toBe(200);
    expect(ok.headers.get("cache-control")).toBe("no-store");
    expect(await ok.json()).toEqual(d);
    const spy = vi.spyOn(console, "error").mockImplementation(() => {});
    const err = serveLive(live({ activity: { id: "1", title: "" } }));
    expect(err.status).toBe(500);
    expect(spy).toHaveBeenCalled();
    spy.mockRestore();
  });
});

describe("ambient screens, allowNotifications and the timer's size and ring", () => {
  const ok = (d: unknown) => {
    const v = validateDocument(d);
    expect(v.errors).toEqual([]);
    return v;
  };
  it("accepts an ambient document, an empty one and expressions", () => {
    ok(doc(text("x"), { ambient: { keepAwake: true, dim: 60, shift: false } }));
    ok(doc(text("x"), { ambient: {} }));
    ok(doc(text("x"), { ambient: { dim: "=state.d" }, state: { d: 30 } }));
    ok(doc(text("x"), { ambient: { dim: 10 } }));
    ok(doc(text("x"), { ambient: { dim: 3600 } }));
  });
  it("refuses a dim between 1 and 9, over 3600, an unknown key, and ambient on a non-object", () => {
    for (const dim of [1, 9, 3601, -5]) expect(msgs(validateDocument(doc(text("x"), { ambient: { dim } })))).toContain("0 (never) or 10 to 3600");
    expect(validateDocument(doc(text("x"), { ambient: { dim: 0 } })).ok).toBe(true);
    expect(validateDocument(doc(text("x"), { ambient: { sleepy: true } })).ok).toBe(false);
    expect(validateDocument(doc(text("x"), { ambient: true })).ok).toBe(false);
  });
  it("accepts allowNotifications from a button, with then and catch, and warns inside onAppear", () => {
    const a = act.allowNotifications({ then: act.toast("On"), catch: act.toast("Off", "error") });
    expect(a).toEqual({ do: "allowNotifications", then: { do: "toast", message: "On" }, catch: { do: "toast", message: "Off", style: "error" } });
    expect(act.allowNotifications()).toEqual({ do: "allowNotifications" });
    const fromButton = ok(doc({ type: "button", label: "Allow", action: a }));
    expect(fromButton.warnings).toEqual([]);
    const onAppear = ok(doc(text("x"), { onAppear: act.allowNotifications() }));
    expect(warns(onAppear)).toContain("notifications-on-appear");
    const nested = ok(doc(text("x"), { onAppear: act.confirm({ title: "t", then: act.allowNotifications() }) }));
    expect(warns(nested)).toContain("notifications-on-appear");
    expect(validateDocument(doc({ type: "button", label: "Allow", action: { do: "allowNotifications", bogus: 1 } })).ok).toBe(false);
  });
  it("checks the timer's size (8 to 400) and its ring (width 1 to 40, total required)", () => {
    ok(doc(timer({ since: 0, running: false, size: 120, ring: { total: 1500000, width: 8, color: "accent", track: "surface3", show: "elapsed" } })));
    ok(doc(timer({ until: 0, size: "=env.width * 0.2", ring: { total: "=state.t", width: "=state.w" } }), { state: { t: 1, w: 8 } }));
    for (const size of [7, 401]) expect(msgs(validateDocument(doc(timer({ since: 0, size }))))).toContain("8 to 400");
    for (const width of [0, 0.5, 41]) expect(msgs(validateDocument(doc(timer({ since: 0, ring: { total: 1, width } }))))).toContain("1 to 40");
    expect(validateDocument(doc({ type: "timer", since: 0, ring: { width: 8 } })).ok).toBe(false);
    expect(validateDocument(doc({ type: "timer", since: 0, ring: { total: 1, show: "all" } })).ok).toBe(false);
    expect(validateDocument(doc({ type: "timer", since: 0, ring: { total: 1, nope: 1 } })).ok).toBe(false);
  });
  it("lets a screen read the new env names", () => {
    const v = validateDocument(screen({ body: vstack([text("='" + "x" + "'"), { type: "text", text: "=env.height + env.orientation + env.notifications" }]) }));
    expect(v.errors).toEqual([]);
    expect(v.warnings).toEqual([]);
  });
});

describe("the web host's live config and service worker", () => {
  const dir = mkdtempSync(join(tmpdir(), "ow-web4-"));
  writeFileSync(join(dir, "index.html"), "<!doctype html><title>x</title>");
  const app = { id: "timer", name: "Timer", color: "#E5533D" };
  const req = (p: string, method = "GET") => new Request(`https://timer.example.com${p}`, { method });

  it("puts live in /__ow/config only when given", async () => {
    const without = webRenderer({ dir, entry: "/api/ui/home", app });
    expect(((await (await without.handle(req("/__ow/config")))!.json()) as Record<string, unknown>).live).toBeUndefined();
    const withLive = webRenderer({ dir, entry: "/api/ui/home", live: "/api/live", app });
    expect(((await (await withLive.handle(req("/__ow/config")))!.json()) as Record<string, unknown>).live).toBe("/api/live");
  });
  it("serves the build's sw.js at /__ow/sw.js, and nothing when the build has none", async () => {
    const web = webRenderer({ dir, entry: "/api/ui/home", live: "/api/live", app });
    expect(await web.handle(req("/__ow/sw.js"))).toBeNull();
    writeFileSync(join(dir, "sw.js"), "self.addEventListener('install', () => {});");
    const r = (await web.handle(req("/__ow/sw.js")))!;
    expect(r.status).toBe(200);
    expect(r.headers.get("content-type")).toBe("text/javascript");
    expect(r.headers.get("cache-control")).toBe("no-cache");
    expect(r.headers.get("service-worker-allowed")).toBe("/");
    expect(r.headers.get("content-security-policy")).toBe(RENDERER_CSP);
    expect(await r.text()).toContain("addEventListener");
    expect(await web.handle(req("/__ow/sw.js", "POST"))).toBeNull();
    expect((await web.handle(req("/__ow/sw.js", "HEAD")))!.status).toBe(200);
  });
  it("lets the page run its own service worker", () => {
    expect(RENDERER_CSP).toMatch(/worker-src 'self'( |;)/);
  });
});
