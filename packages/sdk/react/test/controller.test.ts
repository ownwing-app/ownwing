import { describe, expect, it } from "vitest";
import { ScreenController } from "../src/runtime/controller.ts";
import { tick, world } from "./helpers.ts";

describe("sources", () => {
  it("fetch in parallel, with loading and the select path, and the body is drawn before they arrive", async () => {
    const w = world((c) => ({ body: c.url === "/api/a" ? { data: { items: [1, 2] } } : { n: 5 } }), { data: { a: { url: "/api/a", select: "data.items" }, b: { url: "/api/b" }, fixed: { value: { k: 1 } } } });
    w.ctrl.start();
    expect(w.ctrl.getSnapshot().status.a!.loading).toBe(true);
    expect(w.ctrl.getSnapshot().data.a).toBeNull();
    await w.ctrl.ready;
    const s = w.ctrl.getSnapshot();
    expect(s.data).toEqual({ a: [1, 2], b: { n: 5 }, fixed: { k: 1 } });
    expect(s.status.a).toMatchObject({ loading: false, error: null, offline: false });
    expect(s.status.a!.updatedAt).toBe("2026-03-11T10:00:00Z");
    w.ctrl.stop();
  });
  it("evaluates state with params and env when the screen opens", () => {
    const w = world(() => ({ body: null }), { state: { week: "=startOfWeek(coalesce(params.start, today()))", n: 3 } });
    expect(w.ctrl.getSnapshot().state).toEqual({ week: "2026-03-09", n: 3 });
  });
  it("fetches again when a url expression's value changes, 250 ms (here 5) after the last change, keeping the old value meanwhile", async () => {
    let n = 0;
    const w = world((c) => ({ body: { q: c.url, n: ++n } }), { state: { q: "a" }, data: { d: { url: "='/api/s?q=' + state.q" } } });
    w.ctrl.start();
    await w.ctrl.ready;
    w.ctrl.setState("q", "b");
    w.ctrl.setState("q", "bc");
    expect(w.ctrl.getSnapshot().data.d).toMatchObject({ q: "/api/s?q=a" });
    await tick(60);
    expect(w.ctrl.getSnapshot().data.d).toMatchObject({ q: "/api/s?q=bc" });
    expect(w.calls.map((c) => c.url)).toEqual(["/api/s?q=a", "/api/s?q=bc"]);
    w.ctrl.stop();
  });
  it("a url that gives null isn't fetched and the value is null", async () => {
    const w = world(() => ({ body: { x: 1 } }), { params: undefined, state: { id: null }, data: { t: { url: "=if(state.id == null, null, '/api/t/' + state.id)" } } } as never);
    w.ctrl.start();
    await w.ctrl.ready;
    expect(w.calls).toHaveLength(0);
    expect(w.ctrl.getSnapshot().data.t).toBeNull();
    w.ctrl.stop();
  });
  it("a source that fails keeps its last value and sets error", async () => {
    let fail = false;
    const w = world(() => (fail ? { status: 500, body: { error: "Down for now" } } : { body: { v: 1 } }), { data: { a: { url: "/api/a" } } });
    w.ctrl.start();
    await w.ctrl.ready;
    fail = true;
    await w.ctrl.refresh();
    expect(w.ctrl.getSnapshot().data.a).toEqual({ v: 1 });
    expect(w.ctrl.getSnapshot().status.a!.error).toBe("Down for now");
    w.ctrl.stop();
  });
  it("drops an answer for an older url", async () => {
    const gates = new Map<string, () => void>();
    const w = world((c) => ({ body: { url: c.url } }), { state: { q: "1" }, data: { a: { url: "='/api/a?q=' + state.q" } } });
    const real = w.client.request.bind(w.client);
    w.client.request = async (p, i) => {
      const r = real(p, i);
      if (p.endsWith("q=2")) await new Promise<void>((res) => gates.set(p, res)); // the newer is slow
      return r;
    };
    w.ctrl.start();
    await w.ctrl.ready;
    w.ctrl.setState("q", "2");
    await tick(30);
    w.ctrl.setState("q", "3");
    await tick(30);
    gates.get("/api/a?q=2")?.();
    await tick(20);
    expect(w.ctrl.getSnapshot().data.a).toEqual({ url: "/api/a?q=3" });
    w.ctrl.stop();
  });
});

describe("pages, events and the cache", () => {
  it("appends pages through the cursor and starts again at the first on refresh", async () => {
    const pages: Record<string, unknown> = { "/api/l": { rows: [1, 2], cur: "p2" }, "/api/l?after=p2": { rows: [3], cur: null } };
    const w = world((c) => ({ body: pages[c.url] as never }), { data: { l: { url: "/api/l", page: { items: "rows", next: "cur", param: "after" } } } });
    w.ctrl.start();
    await w.ctrl.ready;
    expect(w.ctrl.getSnapshot().status.l!.more).toBe(true);
    await w.ctrl.more("l");
    expect(w.ctrl.getSnapshot().data.l).toEqual([1, 2, 3]);
    expect(w.ctrl.getSnapshot().status.l!.more).toBe(false);
    await w.ctrl.more("l"); // nothing more: nothing happens
    expect(w.calls).toHaveLength(2);
    await w.ctrl.refresh();
    expect(w.ctrl.getSnapshot().data.l).toEqual([1, 2]);
    w.ctrl.stop();
  });
  it("an event refreshes the sources that list it, once for a burst", async () => {
    let n = 0;
    const w = world(() => ({ body: { n: ++n } }), { data: { a: { url: "/api/a", on: ["things"] }, b: { url: "/api/b" } } });
    w.ctrl.start();
    await w.ctrl.ready;
    w.ctrl.onEvent("things");
    w.ctrl.onEvent("things");
    w.ctrl.onEvent("other");
    await tick(50);
    expect(w.calls.filter((c) => c.url === "/api/a")).toHaveLength(2);
    expect(w.calls.filter((c) => c.url === "/api/b")).toHaveLength(1);
    w.ctrl.stop();
  });
  it("keeps the document and values in the cache, and falls back to them when the extension can't be reached", async () => {
    const doc = { data: { a: { url: "/api/a" }, secret: { url: "/api/s", cache: false } } };
    const w = world(() => ({ body: { v: 1 } }), doc);
    w.ctrl.start();
    await w.ctrl.ready;
    await tick(500);
    const kept = await w.cache.get("/api/ui/x");
    expect(kept!.data).toEqual({ a: { v: 1 } });
    expect(kept!.updatedAt).toBe("2026-03-11T10:00:00Z");
    w.ctrl.stop();
    // later, offline
    const off = world(() => "network", doc);
    const again = new ScreenController({ doc: w.ctrl.doc, path: "/api/ui/x", client: off.client, cache: off.cache, env: off.env, connectivity: off.connectivity, cached: kept });
    again.start();
    await again.ready;
    const s = again.getSnapshot();
    expect(s.data.a).toEqual({ v: 1 });
    expect(s.status.a).toMatchObject({ offline: true, updatedAt: "2026-03-11T10:00:00Z" });
    expect(s.data.secret).toBeNull();
    expect(s.status.secret!.error).toBe("Couldn't reach Demo");
    expect(off.connectivity.offline).toBe(true);
    again.stop();
  });
  it("a screen that says cache: false is never kept", async () => {
    const w = world(() => ({ body: { v: 1 } }), { cache: false, data: { a: { url: "/api/a" } } });
    w.ctrl.start();
    await w.ctrl.ready;
    await tick(500);
    expect(await w.cache.get("/api/ui/x")).toBeNull();
    w.ctrl.stop();
  });
  it("refreshes every source once the connection is back", async () => {
    let up = false;
    const w = world(() => (up ? { body: { v: 2 } } : "network"), { data: { a: { url: "/api/a" } } });
    w.ctrl.start();
    await w.ctrl.ready;
    expect(w.connectivity.offline).toBe(true);
    up = true;
    w.connectivity.set(false);
    await tick(20);
    expect(w.ctrl.getSnapshot().data.a).toEqual({ v: 2 });
    w.ctrl.stop();
  });
});
