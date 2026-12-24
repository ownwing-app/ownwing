// Revision 4 on the web: ambient screens (the shift cycle, the spec's defaults), env's size, orientation and
// notifications, `allowNotifications`, the timer's ring (the vectors) and size, the live activity (fetching, alerts,
// refreshAt, the tab's title, the focus sound), its notifications and the service worker.
import { describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { runInNewContext } from "node:vm";
import { ringFraction, type LiveDocument, type RingSpec } from "@ownwing/sdk/ui";
import { ambientSpec, msToNextMinute, shiftAt, SHIFT_CYCLE } from "../src/runtime/ambient.ts";
import { EnvStore, notificationState, sizeOf } from "../src/runtime/env.ts";
import { allowNotifications, runActions, type NotificationApi } from "../src/runtime/actions.ts";
import { LiveStore, liveNextChange, liveRunning, liveSound, liveTitle, notificationOf } from "../src/runtime/live.ts";
import { notifyAlert, type NotifyEnv } from "../src/runtime/notify.ts";
import { focusSamples } from "../src/runtime/sound.ts";
import { tabTitle } from "../src/runtime/title.ts";
import { fitScale, ringArc, ringOf } from "../src/ui/timer.tsx";
import type { Answer } from "../src/runtime/client.ts";
import type { Clock } from "../src/runtime/ticker.ts";
import { tick, world } from "./helpers.ts";

const vectors = JSON.parse(readFileSync(join(import.meta.dirname, "../../../contracts/ui/vectors.json"), "utf8"));

describe("ambient screens (README § 2.3)", () => {
  it("the shift is eight steps, each within 6 points of the centre, all different, starting at the centre", () => {
    expect(SHIFT_CYCLE).toHaveLength(8);
    expect(SHIFT_CYCLE[0]).toEqual([0, 0]);
    for (const [x, y] of SHIFT_CYCLE) expect(Math.hypot(x, y)).toBeLessThanOrEqual(6 + 1e-9);
    expect(new Set(SHIFT_CYCLE.map((p) => p.join(","))).size).toBe(8);
    // README § 2.3: the cycle every renderer uses
    expect(SHIFT_CYCLE).toEqual([[0, 0], [4, -4], [6, 0], [4, 4], [0, 6], [-4, 4], [-6, 0], [-4, -4]]);
  });
  it("the step is the wall clock's minute mod 8: every screen moves together, the cycle repeats every 8 minutes", () => {
    const t0 = Date.UTC(2026, 11, 6, 10, 0, 0); // a multiple of 8 minutes since the epoch?
    const base = Math.floor(t0 / 60000) % 8;
    for (let m = 0; m < 16; m++) expect(shiftAt(t0 + m * 60000 + 30000)).toEqual(SHIFT_CYCLE[(base + m) % 8]);
    expect(shiftAt(0)).toEqual([0, 0]);
    expect(shiftAt(59999)).toEqual([0, 0]);
    expect(shiftAt(60000)).toEqual(SHIFT_CYCLE[1]);
    expect(shiftAt(8 * 60000)).toEqual([0, 0]);
  });
  it("waits to the next minute", () => {
    expect(msToNextMinute(0)).toBe(60000);
    expect(msToNextMinute(59000)).toBe(1000);
    expect(msToNextMinute(60001)).toBe(59999);
  });
  it("reads `ambient` with its defaults and limits; anything but an object is a plain screen", () => {
    expect(ambientSpec({})).toEqual({ keepAwake: true, dim: 0, shift: true });
    expect(ambientSpec({ keepAwake: false, dim: 60, shift: false })).toEqual({ keepAwake: false, dim: 60, shift: false });
    expect(ambientSpec({ dim: 3 })?.dim).toBe(10);
    expect(ambientSpec({ dim: 99999 })?.dim).toBe(3600);
    expect(ambientSpec({ dim: 0 })?.dim).toBe(0);
    expect(ambientSpec({ dim: "x" })?.dim).toBe(0);
    expect(ambientSpec(null)).toBeNull();
    expect(ambientSpec(true)).toBeNull();
    expect(ambientSpec(undefined)).toBeNull();
  });
});

describe("env: the body's size, orientation, notifications (README § 5.6, § 8.3)", () => {
  it("landscape only when wider than tall", () => {
    expect(sizeOf(844, 390)).toEqual({ width: 844, height: 390, orientation: "landscape", sizeClass: "regular" });
    expect(sizeOf(390, 844)).toEqual({ width: 390, height: 844, orientation: "portrait", sizeClass: "compact" });
    expect(sizeOf(500, 500).orientation).toBe("portrait");
    expect(sizeOf(599.6, 300.2)).toMatchObject({ width: 600, height: 300, sizeClass: "regular" });
  });
  it("the store keeps them and tells its readers once per change", () => {
    const env = new EnvStore({ locale: "en-US", timeZone: "UTC", app: { id: "a", name: "A", color: "#000000" }, person: { sub: "u", name: "", username: "" } });
    const seen = vi.fn();
    env.subscribe(seen);
    env.setSize(844, 390);
    env.setSize(844, 390);
    expect(seen).toHaveBeenCalledTimes(1);
    expect(env.get()).toMatchObject({ width: 844, height: 390, orientation: "landscape" });
  });
  it("a tabs body's page is the body's space while it is drawn, without its bars", () => {
    const env = new EnvStore({ locale: "en-US", timeZone: "UTC", app: { id: "a", name: "A", color: "#000000" }, person: { sub: "u", name: "", username: "" } });
    env.setSize(390, 760);
    env.setTabPage([390, 696]);
    expect(env.get()).toMatchObject({ width: 390, height: 696 });
    env.setSize(390, 700); // the screen's own size changes under it: the page still wins
    expect(env.get()).toMatchObject({ height: 696 });
    env.setTabPage(null);
    expect(env.get()).toMatchObject({ width: 390, height: 700 });
  });
  it("notifications: the permission, or unsupported without the API", () => {
    expect(notificationState({ permission: "granted" })).toBe("granted");
    expect(notificationState({ permission: "denied" })).toBe("denied");
    expect(notificationState({ permission: "default" })).toBe("default");
    expect(notificationState(undefined)).toBe("unsupported");
  });
});

describe("allowNotifications (README § 4.5)", () => {
  const fakeN = (permission: string, answer = "granted") => {
    const N: NotificationApi & { asked: number } = {
      permission,
      asked: 0,
      requestPermission() {
        N.asked++;
        return Promise.resolve(answer).then((p) => ((N.permission = p), p));
      },
    };
    return N;
  };
  const action = { do: "allowNotifications" as const, then: { do: "set" as const, state: "granted", value: "=result.body.granted" }, catch: { do: "set" as const, state: "failed", value: true } };

  it("asks in the same task as the tap (no await before), then runs `then` with {status: 200, body: {granted}} and updates env", async () => {
    const w = world(() => ({ body: {} }));
    const N = fakeN("default");
    const done = allowNotifications(action, w.ctx(), N);
    expect(N.asked).toBe(1); // synchronously
    expect(await done).toBe(true);
    expect(w.ctrl.getSnapshot().state.granted).toBe(true);
    expect(w.env.get().notifications).toBe("granted");
  });
  it("the list's first action reaches the browser synchronously", () => {
    const w = world(() => ({ body: {} }));
    const real = (globalThis as { Notification?: unknown }).Notification;
    const N = fakeN("default", "denied");
    (globalThis as { Notification?: unknown }).Notification = N;
    try {
      void runActions(action, w.ctx());
      expect(N.asked).toBe(1);
    } finally {
      (globalThis as { Notification?: unknown }).Notification = real;
    }
  });
  it("already decided: no question, the answer at once", async () => {
    const w = world(() => ({ body: {} }));
    const N = fakeN("denied");
    await allowNotifications(action, w.ctx(), N);
    expect(N.asked).toBe(0);
    expect(w.ctrl.getSnapshot().state.granted).toBe(false);
    expect(w.env.get().notifications).toBe("denied");
  });
  it("no Notifications API: granted false, env unsupported", async () => {
    const w = world(() => ({ body: {} }));
    await allowNotifications(action, w.ctx(), undefined);
    expect(w.ctrl.getSnapshot().state.granted).toBe(false);
    expect(w.env.get().notifications).toBe("unsupported");
  });
  it("a request that throws goes to `catch` and stops the list", async () => {
    const w = world(() => ({ body: {} }));
    const N: NotificationApi = { permission: "default", requestPermission: () => Promise.reject(new Error("nope")) };
    expect(await allowNotifications(action, w.ctx(), N)).toBe(false);
    expect(w.ctrl.getSnapshot().state.failed).toBe(true);
  });
  it("older Safari answers through the callback", async () => {
    const w = world(() => ({ body: {} }));
    const N: NotificationApi = { permission: "default", requestPermission: (cb) => void setTimeout(() => cb?.("granted"), 1) };
    await allowNotifications(action, w.ctx(), N);
    expect(w.ctrl.getSnapshot().state.granted).toBe(true);
  });
});

describe("the timer's ring and size (README § 4.7)", () => {
  for (const c of vectors.timers.ring.cases as { name: string; spec: RingSpec; total: number; show?: "remaining" | "elapsed"; now: number; expect: number }[]) {
    it(c.name, () => {
      const ring = ringOf({ total: c.total, ...(c.show ? { show: c.show } : {}) })!;
      const f = ringFraction({ ...c.spec, total: ring.total, show: ring.show }, c.now);
      expect(Math.abs(f - c.expect)).toBeLessThan(1e-9);
      // the arc drawn is that share of the circle
      const arc = ringArc(200, ring.width, f);
      expect(Number(arc.dash.split(" ")[0])).toBeCloseTo(f * arc.c, 6);
    });
  }
  it("defaults: width 8 (1–40), accent on the line colour, remaining; no positive total draws the track alone", () => {
    expect(ringOf({ total: 1000 })).toEqual({ total: 1000, width: 8, color: "accent", track: "var(--line)", show: "remaining" });
    expect(ringOf({ total: 0 })!.total).toBeNull();
    expect(ringOf({ total: 1000, width: 99 })!.width).toBe(40);
    expect(ringOf({ total: 1000, width: 0 })!.width).toBe(1);
    expect(ringOf({ total: 1000, show: "elapsed", track: "line" })).toMatchObject({ show: "elapsed", track: "var(--line)" });
    expect(ringOf("nope")).toBeNull();
  });
  it("the circle sits inside the box with the stroke", () => {
    expect(ringArc(100, 10, 1)).toMatchObject({ r: 45 });
    expect(ringArc(100, 10, 2).dash).toBe(ringArc(100, 10, 1).dash);
    expect(ringArc(100, 10, -1).dash.startsWith("0 ")).toBe(true);
  });
  it("the digits shrink to fit, never below 30 %, never grow", () => {
    expect(fitScale(400, 200)).toBe(0.5);
    expect(fitScale(400, 800)).toBe(1);
    expect(fitScale(1000, 100)).toBe(0.3);
    expect(fitScale(0, 100)).toBe(1);
  });
});

// ---- the live activity ----------------------------------------------------------------------------

function fakeClock(start: number) {
  let now = start;
  let seq = 0;
  const timers = new Map<number, { at: number; f: () => void }>();
  const clock: Clock & { advance(ms: number): void; pending: () => number } = {
    now: () => now,
    setTimeout: (f, ms) => (timers.set(++seq, { at: now + ms, f }), seq),
    clearTimeout: (h) => void timers.delete(h as number),
    advance(ms) {
      const end = now + ms;
      for (;;) {
        const next = [...timers.entries()].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
        if (!next) break;
        timers.delete(next[0]);
        now = next[1].at;
        next[1].f();
      }
      now = end;
    },
    pending: () => timers.size,
  };
  return clock;
}
const T0 = Date.UTC(2026, 11, 6, 10, 0, 0);
const doc = (o: Partial<LiveDocument> = {}): LiveDocument => ({
  version: 1,
  activity: { id: "round-1", title: "Focus", timer: { until: T0 + 1500000, running: true, total: 1500000 }, actions: [{ id: "pause", label: "Pause", path: "/api/timer/pause" }, { id: "skip", label: "Skip", path: "/api/timer/skip" }, { id: "stop", label: "Stop", path: "/api/timer/stop" }], sound: "brown", volume: 0.4 },
  alerts: [{ id: "end-1", at: T0 + 1500000, title: "Focus done", body: "Time for a break.", actions: true }],
  ...o,
});
const answer = (body: unknown, status = 200): Answer => ({ status, ok: status < 300, body: body as never, headers: new Headers() });

describe("the live store", () => {
  it("fetches, validates and times each alert; a passed one is skipped; each fetch replaces them", async () => {
    const clock = fakeClock(T0);
    const fired: string[] = [];
    let body: unknown = doc({ alerts: [{ id: "a", at: T0 + 1000, title: "A" }, { id: "past", at: T0 - 1, title: "P" }, { id: "b", at: T0 + 5000, title: "B" }] });
    const store = new LiveStore({ path: "/api/ui/live", request: async () => answer(body), onAlert: (a) => void fired.push(a.id), clock });
    await store.fetch();
    expect(store.activity?.id).toBe("round-1");
    expect(store.scheduled).toBe(2);
    clock.advance(1000);
    expect(fired).toEqual(["a"]);
    body = doc({ alerts: [{ id: "c", at: T0 + 3000, title: "C" }] });
    await store.fetch();
    clock.advance(10000);
    expect(fired).toEqual(["a", "c"]); // b was replaced
  });
  it("an invalid document, an error status or a failed fetch keeps what is shown", async () => {
    const clock = fakeClock(T0);
    let r: () => Promise<Answer> = async () => answer(doc());
    const store = new LiveStore({ path: "/l", request: () => r(), onAlert: () => {}, clock });
    await store.fetch();
    r = async () => answer({ version: 1, activity: { id: "Bad Id!", title: "x" } });
    await store.fetch();
    expect(store.activity?.id).toBe("round-1");
    r = async () => answer({ error: "down" }, 500);
    await store.fetch();
    r = async () => {
      throw new Error("offline");
    };
    await store.fetch();
    expect(store.activity?.id).toBe("round-1");
    expect(store.scheduled).toBe(1);
  });
  it("fetches again at refreshAt", async () => {
    const clock = fakeClock(T0);
    const request = vi.fn(async () => answer(doc({ refreshAt: T0 + 60000, alerts: [] })));
    const store = new LiveStore({ path: "/l", request, onAlert: () => {}, clock });
    await store.fetch();
    expect(request).toHaveBeenCalledTimes(1);
    clock.advance(60000);
    await tick(5);
    expect(request).toHaveBeenCalledTimes(2);
  });
  it("calls while one is on its way coalesce into one more", async () => {
    let n = 0;
    const store = new LiveStore({ path: "/l", request: async () => (n++, await tick(5), answer(doc())), onAlert: () => {}, clock: fakeClock(T0) });
    await Promise.all([store.fetch(), store.fetch(), store.fetch()]);
    expect(n).toBe(2);
  });
  it("stopped: no timer left, no fetch", async () => {
    const clock = fakeClock(T0);
    const request = vi.fn(async () => answer(doc({ refreshAt: T0 + 1000 })));
    const store = new LiveStore({ path: "/l", request, onAlert: () => {}, clock });
    await store.fetch();
    store.stop();
    expect(clock.pending()).toBe(0);
    await store.fetch();
    expect(request).toHaveBeenCalledTimes(1);
  });
});

describe("the tab's title, the sound, the notification", () => {
  const a = doc().activity!;
  it("the counter while it runs, Paused while it holds, nothing without a timer", () => {
    expect(liveTitle(a, T0, "en-US", "Paused")).toBe("25:00 · Focus");
    expect(liveTitle(a, T0 + 1500000 - 754500, "en-US", "Paused")).toBe("12:35 · Focus");
    expect(liveTitle({ ...a, timer: { until: T0, running: false, base: 600000 } }, T0, "en-US", "Paused")).toBe("Paused · Focus");
    expect(liveTitle({ ...a, timer: { since: T0 - 65000, running: true } }, T0, "en-US", "Paused")).toBe("1:05 · Focus");
    expect(liveTitle({ id: "x", title: "Delivery" }, T0, "en-US", "Paused")).toBeNull();
    expect(liveTitle(null, T0, "en-US", "Paused")).toBeNull();
    expect(liveNextChange(a, T0 + 200)).toBe(T0 + 1000);
  });
  it("the title module restores the screen's title when the activity ends", () => {
    tabTitle.reset();
    tabTitle.setScreen("Timer");
    tabTitle.setLive("25:00 · Focus");
    expect(document.title).toBe("25:00 · Focus");
    tabTitle.setScreen("Settings");
    expect(document.title).toBe("25:00 · Focus");
    tabTitle.setLive(null);
    expect(document.title).toBe("Settings");
  });
  it("the focus sound plays while the timer runs, stops when paused or ended", () => {
    expect(liveSound(a, T0)).toEqual({ kind: "brown", volume: 0.4 });
    expect(liveSound(a, T0 + 1500000)).toBeNull();
    expect(liveRunning(a, T0 + 1499999)).toBe(true);
    expect(liveSound({ ...a, timer: { ...a.timer, running: false } }, T0)).toBeNull();
    expect(liveSound({ ...a, sound: null }, T0)).toBeNull();
    expect(liveSound({ ...a, volume: undefined }, T0)?.volume).toBe(0.5);
    expect(liveSound({ ...a, sound: "tick", timer: { since: T0, running: true } }, T0 + 1e9)?.kind).toBe("tick");
  });
  it("noise and tick samples stay within ±0.9", () => {
    let seed = 1;
    const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
    for (const k of ["white", "pink", "brown", "tick"] as const) {
      const s = focusSamples(k, 8000, 1, rnd);
      expect(s.length).toBe(8000);
      const peak = s.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
      expect(peak).toBeLessThanOrEqual(0.9 + 1e-6);
      expect(peak).toBeGreaterThan(0.1);
    }
  });
  it("a notification: tagged by the alert, silent when sound is false, at most two controls and only with actions", () => {
    const n = notificationOf(doc().alerts![0]!, a, "/api/ui/home", { "Accept-Language": "en-US" });
    expect(n.options.tag).toBe("live-end-1");
    expect(n.options.silent).toBe(false);
    expect(n.options.actions).toEqual([{ action: "pause", title: "Pause" }, { action: "skip", title: "Skip" }]);
    expect(n.options.data.actions.map((x) => x.id)).toEqual(["pause", "skip"]);
    expect(n.options.data.open).toBe("/api/ui/home");
    const quiet = notificationOf({ id: "q", at: 1, title: "Q", sound: false }, { ...a, open: "/api/ui/timer" }, "/x", {});
    expect(quiet.options.silent).toBe(true);
    expect(quiet.options.actions).toEqual([]);
    expect(quiet.options.data.open).toBe("/api/ui/timer");
  });
  it("shown through the worker when allowed, a plain one without a worker, nothing when not allowed", async () => {
    const shown: unknown[] = [];
    const reg = { showNotification: async (t: string, o: unknown) => void shown.push([t, o]) } as unknown as ServiceWorkerRegistration;
    const alert = doc().alerts![0]!;
    const granted = class {
      static permission = "granted";
      onclick: (() => void) | null = null;
      constructor(t: string, o: unknown) {
        shown.push(["plain", t, o]);
      }
      close() {}
    } as unknown as NonNullable<NotifyEnv["N"]>;
    expect(await notifyAlert(alert, a, "/e", {}, () => {}, { N: granted, worker: async () => reg })).toBe(true);
    expect((shown[0] as [string])[0]).toBe("Focus done");
    expect(await notifyAlert(alert, a, "/e", {}, () => {}, { N: granted, worker: async () => null })).toBe(true);
    expect((shown[1] as [string, string, { actions?: unknown }])[0]).toBe("plain");
    expect((shown[1] as [string, string, { actions?: unknown }])[2].actions).toBeUndefined();
    const denied = Object.assign(granted, {}) as typeof granted;
    (denied as unknown as { permission: string }).permission = "denied";
    expect(await notifyAlert(alert, a, "/e", {}, () => {}, { N: denied, worker: async () => reg })).toBe(false);
  });
});

describe("the service worker (public/sw.js)", () => {
  const src = readFileSync(join(import.meta.dirname, "../public/sw.js"), "utf8");
  function load(windows: { url: string }[]) {
    const handlers: Record<string, (e: unknown) => void> = {};
    const log: unknown[] = [];
    const clients = windows.map((w) => ({ ...w, postMessage: (m: unknown) => log.push(["post", w.url, m]), focus: async () => log.push(["focus", w.url]) }));
    const self = {
      location: { origin: "https://tasks.example.com" },
      addEventListener: (n: string, f: (e: unknown) => void) => (handlers[n] = f),
      skipWaiting: () => {},
      clients: { matchAll: async () => clients, openWindow: async (u: string) => log.push(["open", u]), claim: async () => {} },
    };
    const fetch = async (url: string, init: unknown) => (log.push(["fetch", url, init]), { ok: true });
    runInNewContext(src, { self, fetch, URL, encodeURIComponent });
    const click = async (action: string, data: unknown) => {
      let p: Promise<unknown> = Promise.resolve();
      handlers.notificationclick!({ action, notification: { data, close: () => log.push(["close"]) }, waitUntil: (x: Promise<unknown>) => (p = x) });
      await p;
    };
    return { handlers, log, click };
  }
  const data = { open: "/api/ui/timer", headers: { "Accept-Language": "fr" }, actions: [{ id: "pause", path: "/api/timer/pause", method: "POST", body: null }, { id: "skip", path: "/api/timer/skip", method: "PATCH", body: { by: 1 } }] };

  it("handles no fetch: it caches nothing", () => {
    const { handlers } = load([]);
    expect(Object.keys(handlers).sort()).toEqual(["activate", "install", "notificationclick"]);
  });
  it("a control calls the extension as the person, then tells the pages to fetch the live document again", async () => {
    const w = load([{ url: "https://tasks.example.com/?entry=/api/ui/home" }]);
    await w.click("skip", data);
    const f = w.log.find((x) => (x as unknown[])[0] === "fetch") as [string, string, { method: string; credentials: string; headers: Record<string, string>; body: string }];
    expect(f[1]).toBe("/api/timer/skip");
    expect(f[2]).toMatchObject({ method: "PATCH", credentials: "same-origin", body: '{"by":1}' });
    expect(f[2].headers).toMatchObject({ "X-OwnWing-UI": "1", "Content-Type": "application/json", "Accept-Language": "fr" });
    expect(w.log).toContainEqual(["post", "https://tasks.example.com/?entry=/api/ui/home", { type: "live-refresh" }]);
  });
  it("a control on another host is never called", async () => {
    const w = load([]);
    await w.click("evil", { actions: [{ id: "evil", path: "//evil.example/x" }] });
    expect(w.log.some((x) => (x as unknown[])[0] === "fetch")).toBe(false);
  });
  it("a tap brings an open page forward on the activity's screen, else opens one there", async () => {
    const open = load([{ url: "https://tasks.example.com/" }]);
    await open.click("", data);
    expect(open.log).toContainEqual(["focus", "https://tasks.example.com/"]);
    expect(open.log).toContainEqual(["post", "https://tasks.example.com/", { type: "live-open", open: "/api/ui/timer" }]);
    const none = load([]);
    await none.click("", data);
    expect(none.log).toContainEqual(["open", "/?entry=%2Fapi%2Fui%2Ftimer"]);
  });
});
