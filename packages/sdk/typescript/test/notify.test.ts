import { describe, expect, it } from "vitest";
import { NotifyError, notificationsRoutes, notifier } from "../src/notify.js";

type Call = { url: string; method: string; body: unknown };

/** A stand-in for OwnWing's internal routes: answers by path, records every call. */
function ownwing(answers: Record<string, (body: unknown, url: URL) => [number, unknown]>) {
  const calls: Call[] = [];
  const f = (async (input: string | URL | Request, init?: RequestInit) => {
    const url = new URL(String(input));
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    calls.push({ url: url.toString(), method: init?.method ?? "GET", body });
    const a = answers[url.pathname];
    if (!a) return new Response(JSON.stringify({ error: "no" }), { status: 404 });
    const [status, v] = a(body, url);
    return new Response(JSON.stringify(v), { status, headers: { "content-type": "application/json" } });
  }) as typeof fetch;
  return { f, calls };
}

describe("notifier", () => {
  it("posts as itself: no app, no key, only the contract's fields", async () => {
    const o = ownwing({ "/internal/notifications": () => [201, { id: "n_1", kept: true }] });
    const n = notifier({ ownwing: "http://id:3000/", fetch: o.f });
    expect(n.ownwing).toBe("http://id:3000");
    const kept = await n.post("owner", { kind: "round.done", title: "Focus done", body: "Time for a break.", url: "/", key: "round", extra: 1 } as never);
    expect(kept).toBe(true);
    expect(o.calls[0]).toEqual({ url: "http://id:3000/internal/notifications", method: "POST", body: { kind: "round.done", title: "Focus done", body: "Time for a break.", url: "/", key: "round", sub: "owner" } });
  });

  it("throws NotifyError on a refusal, with OwnWing's reason", async () => {
    const o = ownwing({ "/internal/notifications": () => [400, { error: "kind: not one the manifest's notifications.kinds declares" }] });
    const n = notifier({ fetch: o.f });
    await expect(n.post("owner", { kind: "x", title: "t" })).rejects.toThrow(NotifyError);
    await expect(n.post("owner", { kind: "x", title: "t" })).rejects.toThrow(/declares/);
  });

  it("kept false when the person turned the app off", async () => {
    const o = ownwing({ "/internal/notifications": () => [200, { kept: false }] });
    expect(await notifier({ fetch: o.f }).post("owner", { kind: "k", title: "t" })).toBe(false);
  });

  it("asks for the person once in a while, and writes in their language", async () => {
    let t = 0;
    const o = ownwing({
      "/internal/notifications/person": (_b, url) => [200, { locale: url.searchParams.get("sub") === "u_fr" ? "fr" : "en", on: true }],
      "/internal/notifications": () => [201, { id: "n_1", kept: true }],
    });
    const n = notifier({ fetch: o.f, now: () => t });
    const seen: string[] = [];
    expect(await n.notify("u_fr", (l) => (seen.push(l), { kind: "k", title: l === "fr" ? "Terminé" : "Done" }))).toBe(true);
    expect(await n.notify("u_fr", (l) => (seen.push(l), { kind: "k", title: "x" }))).toBe(true);
    expect(seen).toEqual(["fr", "fr"]);
    expect(o.calls.filter((c) => c.url.includes("/person")).length).toBe(1);
    expect((o.calls[1]!.body as { title: string }).title).toBe("Terminé");
    t = 6 * 60_000;
    await n.notify("u_fr", () => ({ kind: "k", title: "x" }));
    expect(o.calls.filter((c) => c.url.includes("/person")).length).toBe(2);
  });

  it("skips a person who turned the app off, without writing anything", async () => {
    const o = ownwing({ "/internal/notifications/person": () => [200, { locale: "en", on: false }] });
    const n = notifier({ fetch: o.f });
    expect(await n.notify("owner", () => {
      throw new Error("never written");
    })).toBe(false);
    expect(o.calls.length).toBe(1);
  });

  it("never throws: OwnWing unreachable is logged", async () => {
    const logs: string[] = [];
    const n = notifier({ fetch: (async () => {
      throw new Error("ENOTFOUND id");
    }) as typeof fetch, log: (m) => logs.push(m) });
    expect(await n.notify("owner", () => ({ kind: "k", title: "t" }))).toBe(false);
    expect(logs.length).toBe(1);
    expect(logs[0]).toMatch(/ENOTFOUND/);
  });
});

describe("notificationsRoutes", () => {
  const o = ownwing({
    "/internal/notifications": (_b, url) => [200, { items: [], unread: 0, apps: [], next: null, q: Object.fromEntries(url.searchParams) }],
    "/internal/notifications/read": (b) => [200, { unread: 0, b }],
    "/internal/notifications/clear": (b) => [200, { unread: 0, b }],
  });
  const relay = notificationsRoutes(notifier({ fetch: o.f }));
  const req = (path: string, init?: RequestInit) => new Request(`https://pomodoro.example.com${path}`, init);

  it("lists for the session's person only, the page's paging passed on", async () => {
    const r = await relay(req("/api/notifications?since=12&limit=500&sub=someone-else&app=files"), "owner");
    expect(r!.status).toBe(200);
    expect(((await r!.json()) as { q: unknown }).q).toEqual({ sub: "owner", since: "12", limit: "100" });
  });

  it("marks read and clears, all or some", async () => {
    const all = await relay(req("/api/notifications/read", { method: "POST", body: "{}" }), "owner");
    expect(((await all!.json()) as { b: unknown }).b).toEqual({ sub: "owner" });
    const some = await relay(req("/api/notifications/clear", { method: "POST", body: JSON.stringify({ ids: ["n_a"], sub: "x" }) }), "owner");
    expect(((await some!.json()) as { b: unknown }).b).toEqual({ sub: "owner", ids: ["n_a"] });
    expect((await relay(req("/api/notifications/clear", { method: "POST", body: JSON.stringify({ ids: [1] }) }), "owner"))!.status).toBe(400);
  });

  it("answers null for anything else", async () => {
    expect(await relay(req("/api/notifications/read"), "owner")).toBeNull();
    expect(await relay(req("/api/state"), "owner")).toBeNull();
    expect(await relay(req("/api/notifications", { method: "POST", body: "{}" }), "owner")).toBeNull();
  });

  it("502 when OwnWing doesn't answer", async () => {
    const down = notificationsRoutes(notifier({ fetch: (async () => {
      throw new Error("down");
    }) as typeof fetch, log: () => {} }));
    expect((await down(req("/api/notifications"), "owner"))!.status).toBe(502);
  });
});
