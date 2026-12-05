import { describe, expect, it, vi } from "vitest";
import { CACHE_LIMIT, memoryCache, pickEvictions } from "../src/runtime/cache.ts";
import { getPath, isLocalPath, paramsOf, setPath } from "../src/runtime/values.ts";
import { validateValue } from "../src/ui/forms.tsx";
import { StepUp } from "../src/runtime/stepup.ts";
import { color, radius, space, timing, transition } from "../src/runtime/style.ts";
import { Client, NetworkError } from "../src/runtime/client.ts";

describe("the offline cache", () => {
  it("evicts the least recently opened first, until the rest fits in 50 MB", () => {
    const e = (key: string, mb: number, opened: number) => ({ key, size: mb * 1024 * 1024, opened });
    expect(pickEvictions([e("a", 30, 3), e("b", 30, 1), e("c", 10, 2)])).toEqual(["b"]);
    expect(pickEvictions([e("a", 30, 3), e("b", 30, 1), e("c", 30, 2)])).toEqual(["b", "c"]);
    expect(pickEvictions([e("a", 1, 1)])).toEqual([]);
    expect(CACHE_LIMIT).toBe(50 * 1024 * 1024);
  });
  it("memoryCache keeps a screen, drops over the limit, and clears (signing out)", async () => {
    const c = memoryCache(200);
    const doc = { version: 1 as const, body: { type: "spacer" as const } };
    await c.put("/a", { doc, data: { x: "y".repeat(120) }, updatedAt: "t" });
    await new Promise((r) => setTimeout(r, 2));
    await c.put("/b", { doc, data: { x: "z".repeat(120) }, updatedAt: "t" });
    expect(await c.get("/a")).toBeNull(); // the least recently opened went
    expect((await c.get("/b"))!.data.x).toHaveLength(120);
    await c.clear();
    expect(await c.get("/b")).toBeNull();
  });
});

describe("values", () => {
  it("setPath copies maps along the way and creates them", () => {
    const a = { x: { y: 1 }, z: 2 };
    const b = setPath(a, "x.w.q", 3);
    expect(b).toEqual({ x: { y: 1, w: { q: 3 } }, z: 2 });
    expect(a).toEqual({ x: { y: 1 }, z: 2 });
    expect(setPath({ x: 5 }, "x.y", 1)).toEqual({ x: { y: 1 } });
  });
  it("getPath follows dotted paths and gives null for what is missing", () => {
    expect(getPath({ data: { items: [1, 2] } }, "data.items")).toEqual([1, 2]);
    expect(getPath({ a: 1 }, "b.c")).toBeNull();
    expect(getPath({ a: [5, 6] }, "a.1")).toBe(6);
  });
  it("accepts only paths on this app", () => {
    for (const ok of ["/api/x", "/api/x?a=1&b=/c", "/"]) expect(isLocalPath(ok), ok).toBe(true);
    for (const bad of ["https://x", "//x", "/\\x", "api/x", "javascript:1", "/a b", null, 3]) expect(isLocalPath(bad), String(bad)).toBe(false);
  });
  it("reads a screen's params from its path", () => expect(paramsOf("/api/ui/task?id=7&x=a%20b")).toEqual({ id: "7", x: "a b" }));
});

describe("form validation", () => {
  const f = (r: object, v: never, custom: never = null as never) => validateValue({ kind: "text", ...r }, v, custom);
  it("required: not null, not empty text, not an empty list; zero and false pass", () => {
    for (const v of [null, "", []]) expect(f({ required: true }, v as never)).toBe("This field is required");
    for (const v of [0, false, "a", [1]]) expect(f({ required: true }, v as never)).toBeNull();
    expect(f({}, "" as never)).toBeNull();
  });
  it("counts code points for minLength and maxLength", () => {
    expect(f({ maxLength: 2 }, "😀😀" as never)).toBeNull();
    expect(f({ maxLength: 2 }, "😀😀😀" as never)).toMatch(/At most 2 characters/);
    expect(f({ minLength: 3 }, "ab" as never)).toMatch(/At least 3 characters/);
  });
  it("compares numbers with min and max, and dates as dates", () => {
    expect(validateValue({ kind: "number", min: 1, max: 5 }, 0)).toMatch(/at least 1/);
    expect(validateValue({ kind: "number", min: 1, max: 5 }, 6)).toMatch(/at most 5/);
    expect(validateValue({ kind: "number", min: 1, max: 5 }, 3)).toBeNull();
    expect(validateValue({ kind: "date", min: "2026-01-01" }, "2025-12-31")).toMatch(/at least/);
    expect(validateValue({ kind: "date", min: "2026-01-01" }, "2026-02-01")).toBeNull();
  });
  it("shows the validate expression's message after the built-in rules", () => {
    expect(f({}, "x" as never, "Already taken" as never)).toBe("Already taken");
    expect(f({ required: true }, "" as never, "Already taken" as never)).toBe("This field is required");
    expect(f({}, "x" as never, null as never)).toBeNull();
  });
});

describe("step-up", () => {
  const mem = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k), m };
  };
  it("sends the person to OwnWing ID's prompt=login round trip, remembering what wanted it", () => {
    const store = mem();
    const go = vi.fn();
    const su = new StepUp(store, go, () => 1000);
    expect(su.ensure({ stack: ["/api/ui/home"], actions: { do: "toast", message: "x" }, scope: { item: { id: 1 } } }, "/ui?x=1")).toBe(false);
    expect(go).toHaveBeenCalledWith("/auth/login?prompt=login&next=%2Fui%3Fx%3D1");
    expect(JSON.parse(store.m.get("ownwing-ui-stepup")!)).toMatchObject({ stack: ["/api/ui/home"], scope: { item: { id: 1 } } });
  });
  it("on return, the session counts as fresh for under a minute and the action comes back once", () => {
    const store = mem();
    let now = 1000;
    new StepUp(store, () => {}, () => now).ensure({ stack: [], actions: { do: "back" }, scope: {} }, "/");
    now += 4000;
    const back = new StepUp(store, () => {}, () => now);
    expect(back.fresh).toBe(false);
    expect(back.resume()?.actions).toEqual({ do: "back" });
    expect(back.fresh).toBe(true);
    expect(back.ensure({ stack: [], actions: { do: "back" }, scope: {} }, "/")).toBe(true);
    expect(back.resume()).toBeNull();
    now += 56_000;
    expect(back.fresh).toBe(false);
  });
  it("forgets an interrupted round trip after five minutes", () => {
    const store = mem();
    let now = 0;
    new StepUp(store, () => {}, () => now).ensure({ stack: [], actions: { do: "back" }, scope: {} }, "/");
    now = 6 * 60 * 1000;
    expect(new StepUp(store, () => {}, () => now).resume()).toBeNull();
  });
});

describe("tokens", () => {
  it("maps colour tokens to the shell's variables and accepts hex, nothing else", () => {
    expect(color("accent")).toBe("var(--accent)");
    expect(color("red")).toBe("var(--c-red)");
    expect(color("clear")).toBe("transparent");
    expect(color("#ff8800")).toBe("#ff8800");
    expect(color("#ff880080")).toBe("#ff880080");
    expect(color("rgb(0,0,0)")).toBeUndefined();
    expect(color("nonsense")).toBeUndefined();
  });
  it("spaces and radii follow § 3", () => {
    expect(["none", "xxs", "xs", "sm", "md", "lg", "xl", "xxl", 5].map(space)).toEqual([0, 2, 4, 8, 12, 16, 24, 32, 5]);
    expect(["none", "small", "control", "card", "sheet", 3].map(radius)).toEqual([0, 8, 14, 24, 28, 3]);
    expect(radius("pill")).toBeGreaterThan(1000);
  });
  it("animations: none and reduced motion give no transition; a spring with bounce overshoots", () => {
    expect(transition({ type: "none" }, "opacity", false)).toBeUndefined();
    expect(transition({ type: "ease", duration: 200 }, "opacity", true)).toBeUndefined();
    expect(transition({ type: "ease", duration: 200 }, "opacity, transform", false)).toBe(`opacity 200ms ${timing({ type: "ease" })}, transform 200ms ${timing({ type: "ease" })}`);
    expect(timing({ type: "spring", bounce: 0.3 })).toMatch(/cubic-bezier\(0.34, 1.66/);
  });
});

describe("the client", () => {
  it("answers parse JSON, and a refused host never leaves", async () => {
    const f = vi.fn(async () => new Response('{"a":1}', { status: 200 }));
    const c = new Client({ locale: () => "fr", timeZone: "Europe/Paris", fetch: f as unknown as typeof fetch });
    expect((await c.request("/api/x")).body).toEqual({ a: 1 });
    await expect(c.request("https://evil.example/x")).rejects.toThrow(/not a path/);
    expect(f).toHaveBeenCalledTimes(1);
    expect((f.mock.calls[0] as unknown as [string, { headers: Record<string, string> }])[1].headers["Accept-Language"]).toBe("fr");
  });
  it("turns a failed fetch into a NetworkError and renews a 401 once", async () => {
    const c = new Client({ locale: () => "en", timeZone: "UTC", fetch: (async () => { throw new TypeError("x"); }) as unknown as typeof fetch });
    await expect(c.request("/api/x")).rejects.toBeInstanceOf(NetworkError);
    let n = 0;
    const renew = vi.fn(async () => true);
    const c2 = new Client({ locale: () => "en", timeZone: "UTC", renew, fetch: (async () => new Response(n++ ? "{}" : "", { status: n === 1 ? 401 : 200 })) as unknown as typeof fetch });
    expect((await c2.request("/api/x")).status).toBe(200);
    expect(renew).toHaveBeenCalledTimes(1);
  });
  it("signs out on a 401 that stays a 401", async () => {
    const out = vi.fn();
    const c = new Client({ locale: () => "en", timeZone: "UTC", onSignedOut: out, fetch: (async () => new Response("", { status: 401 })) as unknown as typeof fetch });
    await c.request("/api/x");
    expect(out).toHaveBeenCalled();
  });
});
