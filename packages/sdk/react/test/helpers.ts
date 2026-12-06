// A fake world for the action and controller tests: a scripted fetch, a recording host.
import type { Json, ScreenDocument } from "@ownwing/sdk/ui";
import { Client } from "../src/runtime/client.ts";
import { Connectivity, memoryCache } from "../src/runtime/cache.ts";
import { EnvStore } from "../src/runtime/env.ts";
import { ScreenController } from "../src/runtime/controller.ts";
import type { ActionContext, Host } from "../src/runtime/actions.ts";

export interface Call {
  url: string;
  method: string;
  headers: Record<string, string>;
  body: unknown;
}

export type Route = (call: Call) => { status?: number; body?: unknown; headers?: Record<string, string> } | "network";

export function world(routes: Route, doc: Partial<ScreenDocument> = {}, o: { debounceMs?: number } = {}) {
  const calls: Call[] = [];
  const fetchFn = (async (input: string, init: RequestInit = {}) => {
    const call: Call = { url: String(input), method: init.method ?? "GET", headers: (init.headers ?? {}) as Record<string, string>, body: typeof init.body === "string" ? JSON.parse(init.body) : init.body };
    calls.push(call);
    const r = routes(call);
    if (r === "network") throw new TypeError("failed to fetch");
    const text = r.body === undefined ? "" : JSON.stringify(r.body);
    return new Response(text || null, { status: r.status ?? 200, headers: r.headers });
  }) as unknown as typeof fetch;
  const connectivity = new Connectivity();
  connectivity.offline = false;
  const env = new EnvStore({ locale: "en-US", timeZone: "UTC", app: { id: "demo", name: "Demo", color: "#1068f0" }, person: { sub: "u", name: "Alice", username: "alice" } }, () => new Date("2026-03-11T10:00:00Z"));
  const client = new Client({ base: "", locale: () => "en-US", timeZone: "UTC", fetch: fetchFn, onReach: (ok) => connectivity.set(!ok) });
  const cache = memoryCache();
  const document = { version: 1, body: { type: "spacer" }, ...doc } as ScreenDocument;
  const ctrl = new ScreenController({ doc: document, path: "/api/ui/x", client, cache, env, connectivity, debounceMs: o.debounceMs ?? 5 });
  const events: string[] = [];
  const host: Host = {
    navigate: (to, present) => void events.push(`navigate ${present} ${to}`),
    back: () => void events.push("back"),
    confirm: async (o) => (events.push(`confirm ${o.title}`), confirmAnswer.value),
    toast: (m, s) => void events.push(`toast ${s} ${m}`),
    open: (u) => void events.push(`open ${u}`),
    share: async (o) => void events.push(`share ${JSON.stringify(o)}`),
    copy: async (t) => void events.push(`copy ${t}`),
    scrollTo: (id) => void events.push(`scroll ${id}`),
    stepUp: async () => (events.push("stepUp"), stepUpAnswer.value),
    replaceScreen: () => void events.push("replace"),
  };
  const confirmAnswer = { value: true };
  const stepUpAnswer = { value: true };
  const ctx = (extra: Record<string, Json> = {}, block = "b"): ActionContext => ({ ctrl, client, host, env, connectivity, extra, block });
  return { calls, ctrl, client, host, events, env, connectivity, cache, ctx, confirmAnswer, stepUpAnswer };
}

export const tick = (ms = 20) => new Promise((r) => setTimeout(r, ms));
