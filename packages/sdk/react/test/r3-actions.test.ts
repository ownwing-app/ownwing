// Revision 3's actions: download, http progress (XHR), toast action and duration, capture.
import { afterEach, describe, expect, it, vi } from "vitest";
import { Client } from "../src/runtime/client.ts";
import { runActions } from "../src/runtime/actions.ts";
import { registerCapture } from "../src/runtime/capture.ts";
import { clampDuration, dispositionName, fileNameFor, MAX_DOWNLOAD, readLimited, TooLarge } from "../src/runtime/download.ts";
import { tick, world } from "./helpers.ts";

const bytes = (n: number) => new ReadableStream<Uint8Array>({ start(c) { c.enqueue(new Uint8Array(n / 2)); c.enqueue(new Uint8Array(n / 2)); c.close(); } });

describe("download.ts: names, durations, limits", () => {
  it("reads Content-Disposition: quoted, bare, escaped, RFC 5987, no paths", () => {
    expect(dispositionName('attachment; filename="invoices.csv"')).toBe("invoices.csv");
    expect(dispositionName("attachment; filename=report.pdf")).toBe("report.pdf");
    expect(dispositionName('attachment; filename="a \\"b\\".txt"')).toBe('a "b".txt');
    expect(dispositionName("attachment; filename=\"x.txt\"; filename*=UTF-8''caf%C3%A9.txt")).toBe("café.txt");
    expect(dispositionName('attachment; filename="../../etc/passwd"')).toBe("passwd");
    expect(dispositionName('attachment; filename=".."')).toBeNull();
    expect(dispositionName("inline")).toBeNull();
    expect(dispositionName(null)).toBeNull();
  });
  it("names the file: the answer's, the action's, the path's last part", () => {
    expect(fileNameFor('attachment; filename="a.csv"', "b.csv", "/api/x/c.csv")).toBe("a.csv");
    expect(fileNameFor(null, "b.csv", "/api/x/c.csv")).toBe("b.csv");
    expect(fileNameFor(null, undefined, "/api/x/c%20d.csv?y=1")).toBe("c d.csv");
    expect(fileNameFor(null, undefined, "/")).toBe("download");
  });
  it("clamps a toast's duration to 2,000–10,000 ms", () => {
    expect(clampDuration(500)).toBe(2000);
    expect(clampDuration(99999)).toBe(10000);
    expect(clampDuration(5000)).toBe(5000);
    expect(clampDuration(undefined)).toBeUndefined();
    expect(clampDuration("x")).toBeUndefined();
  });
  it("refuses over the limit by Content-Length and while streaming, and reports progress", async () => {
    const big = new Response("x", { headers: { "Content-Length": String(MAX_DOWNLOAD + 1) } });
    await expect(readLimited(big)).rejects.toBeInstanceOf(TooLarge);
    const stream = new Response(bytes(100), { headers: { "Content-Length": "100" } });
    const seen: number[] = [];
    expect((await readLimited(stream, (p) => seen.push(p))).size).toBe(100);
    expect(seen.at(-1)).toBe(1);
    const lying = new Response(bytes(100));
    await expect(readLimited(lying, undefined, 50)).rejects.toBeInstanceOf(TooLarge);
  });
});

function downloadWorld(route: (u: string, init: RequestInit) => Response | "network", state: Record<string, unknown> = {}) {
  const w = world(() => ({ body: null }), { state: state as never });
  const calls: { url: string; method: string; body: unknown }[] = [];
  const client = new Client({
    base: "",
    locale: () => "en-US",
    timeZone: "UTC",
    fetch: (async (u: string, init: RequestInit = {}) => {
      calls.push({ url: String(u), method: init.method ?? "GET", body: init.body });
      const r = route(String(u), init);
      if (r === "network") throw new TypeError("failed");
      return r;
    }) as unknown as typeof fetch,
    onReach: (ok) => w.connectivity.set(!ok),
  });
  const saved: { name: string; size: number }[] = [];
  vi.stubGlobal("URL", Object.assign(URL, { createObjectURL: () => "blob:x", revokeObjectURL: () => {} }));
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
    saved.push({ name: this.download, size: -1 });
  });
  return { ...w, calls, saved, ctx: (extra = {}) => ({ ...w.ctx(extra), client }) };
}
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("actions: download", () => {
  const csv = (extra: Record<string, string> = {}) => new Response("a,b\n1,2\n", { headers: { "Content-Type": "text/csv", "Content-Disposition": 'attachment; filename="invoices.csv"', ...extra } });
  it("keeps the file under the answer's name, with the extension's headers, and runs then with result", async () => {
    const w = downloadWorld(() => csv(), { p: null });
    const ok = await runActions({ do: "download", path: "/api/invoices/export.csv", filename: "other.csv", progress: "p", then: { do: "set", state: "done", value: "=result.body.filename" } }, w.ctx());
    expect(ok).toBe(true);
    expect(w.saved).toEqual([{ name: "invoices.csv", size: -1 }]);
    expect(w.calls[0]).toMatchObject({ url: "/api/invoices/export.csv", method: "GET" });
    expect(w.ctrl.getSnapshot().state.p).toBeNull();
    expect(w.ctrl.getSnapshot().state.done).toBe("invoices.csv");
  });
  it("uses filename, then the path, when the answer names none", async () => {
    const w = downloadWorld(() => new Response("x"));
    await runActions({ do: "download", path: "/api/a/b.txt", filename: "mine.txt" }, w.ctx());
    await runActions({ do: "download", path: "/api/a/b.txt" }, w.ctx());
    expect(w.saved.map((s) => s.name)).toEqual(["mine.txt", "b.txt"]);
  });
  it("asks the step-up first, and again on a 403 that asks for one", async () => {
    let n = 0;
    const w = downloadWorld(() => (n++ === 0 ? new Response('{"stepUp":true}', { status: 403 }) : csv()));
    expect(await runActions({ do: "download", path: "/api/x", stepUp: true, reason: "Export" }, w.ctx())).toBe(true);
    expect(w.events.filter((e) => e === "stepUp")).toHaveLength(2);
    expect(w.saved).toHaveLength(1);
    const w2 = downloadWorld(() => csv());
    w2.stepUpAnswer.value = false;
    expect(await runActions({ do: "download", path: "/api/x", stepUp: true }, w2.ctx())).toBe(false);
    expect(w2.calls).toHaveLength(0);
  });
  it("fails like http: catch with result, else a toast; nothing is kept", async () => {
    const w = downloadWorld(() => new Response('{"error":"Nope"}', { status: 404 }));
    expect(await runActions({ do: "download", path: "/api/x", catch: { do: "set", state: "err", value: "=result.body.error" } }, w.ctx())).toBe(false);
    expect(w.ctrl.getSnapshot().state.err).toBe("Nope");
    const w2 = downloadWorld(() => new Response('{"error":"Nope"}', { status: 404 }));
    await runActions({ do: "download", path: "/api/x" }, w2.ctx());
    expect(w2.events).toContain("toast error Nope");
    expect(w2.saved).toHaveLength(0);
  });
  it("refuses a file over 200 MiB and an address off this app, and is silent offline-free of side effects", async () => {
    const w = downloadWorld(() => new Response("x", { headers: { "Content-Length": String(MAX_DOWNLOAD + 1) } }));
    expect(await runActions({ do: "download", path: "/api/big" }, w.ctx())).toBe(false);
    expect(w.saved).toHaveLength(0);
    expect(w.events.some((e) => e.startsWith("toast error"))).toBe(true);
    const w2 = downloadWorld(() => csv());
    expect(await runActions({ do: "download", path: "https://evil.example/x" }, w2.ctx())).toBe(false);
    expect(w2.calls).toHaveLength(0);
    w2.connectivity.offline = true;
    expect(await runActions({ do: "download", path: "/api/x" }, w2.ctx())).toBe(false);
    expect(w2.calls).toHaveLength(0);
  });
  it("share mode falls back to saving when the browser can't share files", async () => {
    const w = downloadWorld(() => csv());
    await runActions({ do: "download", path: "/api/x", mode: "share" }, w.ctx());
    expect(w.saved).toHaveLength(1);
    vi.stubGlobal("navigator", { canShare: () => true, share: vi.fn().mockRejectedValue(Object.assign(new Error("x"), { name: "AbortError" })) });
    const w2 = downloadWorld(() => csv());
    expect(await runActions({ do: "download", path: "/api/x", mode: "share" }, w2.ctx())).toBe(true);
    expect(w2.saved).toHaveLength(0); // cancelled: quietly
  });
  it("ignores a second tap on the same block", async () => {
    let release!: () => void;
    const gate = new Promise<void>((r) => (release = r));
    const w = downloadWorld(() => csv());
    const slow = w.client.raw.bind(w.client);
    const ctx = w.ctx();
    ctx.client.raw = async (...a) => (await gate, slow(...a));
    const first = runActions({ do: "download", path: "/api/x" }, ctx);
    await tick();
    expect(await runActions({ do: "download", path: "/api/x" }, ctx)).toBe(false);
    release();
    expect(await first).toBe(true);
  });
});

// a scripted XMLHttpRequest
class FakeXHR {
  static last: FakeXHR;
  upload: { onprogress: ((e: { lengthComputable: boolean; loaded: number; total: number }) => void) | null } = { onprogress: null };
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  ontimeout: (() => void) | null = null;
  onabort: (() => void) | null = null;
  withCredentials = false;
  status = 0;
  responseText = "";
  headers: Record<string, string> = {};
  method = "";
  url = "";
  sent: unknown;
  constructor() {
    FakeXHR.last = this;
  }
  open(m: string, u: string) {
    this.method = m;
    this.url = u;
  }
  setRequestHeader(k: string, v: string) {
    this.headers[k] = v;
  }
  getAllResponseHeaders() {
    return "content-type: application/json\r\n";
  }
  abort() {
    this.onabort?.();
  }
  send(b: unknown) {
    this.sent = b;
  }
}

describe("actions: http progress", () => {
  const act = { do: "http", method: "POST", path: "/api/import", encoding: "multipart", body: { note: "hi" }, progress: "up", then: { do: "set", state: "got", value: "=result.body.imported" } } as const;
  const make = () => {
    const w = world(() => ({ body: null }), { state: { up: null, got: null } });
    const client = new Client({ base: "", locale: () => "en-US", timeZone: "UTC", xhr: FakeXHR as unknown as typeof XMLHttpRequest, onReach: (ok) => w.connectivity.set(!ok) });
    return { w, ctx: { ...w.ctx(), client } };
  };
  it("sends a multipart body with XMLHttpRequest, sets the path from 0 to 1, then null", async () => {
    const { w, ctx } = make();
    const run = runActions(act, ctx);
    await tick();
    const x = FakeXHR.last;
    expect(x.method).toBe("POST");
    expect(x.withCredentials).toBe(true);
    expect(x.headers).toMatchObject({ "X-OwnWing-UI": "1", "X-OwnWing-Platform": "web" });
    expect(x.headers["Content-Type"]).toBeUndefined(); // the browser adds the boundary
    expect(x.sent).toBeInstanceOf(FormData);
    x.upload.onprogress?.({ lengthComputable: true, loaded: 25, total: 100 });
    expect(w.ctrl.getSnapshot().state.up).toBe(0.25);
    x.upload.onprogress?.({ lengthComputable: true, loaded: 100, total: 100 });
    expect(w.ctrl.getSnapshot().state.up).toBe(1);
    x.status = 200;
    x.responseText = '{"imported":["INV-1"]}';
    x.onload?.();
    expect(await run).toBe(true);
    expect(w.ctrl.getSnapshot().state.up).toBeNull();
    expect(w.ctrl.getSnapshot().state.got).toEqual(["INV-1"]);
  });
  it("is null again after a failure, which fails like http", async () => {
    const { w, ctx } = make();
    const run = runActions(act, ctx);
    await tick();
    FakeXHR.last.onerror?.();
    expect(await run).toBe(false);
    expect(w.ctrl.getSnapshot().state.up).toBeNull();
    expect(w.events.some((e) => e.startsWith("toast error"))).toBe(true);
  });
  it("without progress, or with a json body, uses fetch as before", async () => {
    const w = world(() => ({ body: { ok: true } }));
    await runActions({ do: "http", path: "/api/x", encoding: "multipart", body: { a: 1 } }, w.ctx());
    expect(w.calls).toHaveLength(1);
  });
});

describe("actions: toast and capture", () => {
  it("passes the button and a clamped duration to the host; the button runs its action in the screen's context", async () => {
    const w = world(() => ({ body: null }), { state: { n: 0 } });
    let got: Parameters<typeof w.host.toast>[2];
    w.host.toast = (_m, _s, o) => void (got = o);
    await runActions({ do: "toast", message: "Archived", action: { label: "Undo", action: { do: "set", state: "n", value: 7 } }, duration: 99999 }, w.ctx());
    expect(got?.duration).toBe(10000);
    expect(got?.action?.label).toBe("Undo");
    got!.action!.run();
    await tick();
    expect(w.ctrl.getSnapshot().state.n).toBe(7);
    await runActions({ do: "toast", message: "Plain" }, w.ctx());
    expect(got).toEqual({ action: undefined, duration: undefined });
  });
  it("capture opens the named field's camera, and warns (continuing) when there is none", async () => {
    const w = world(() => ({ body: null }));
    const open = vi.fn();
    const off = registerCapture(["expense.receipt", "draft.photo"], open);
    expect(await runActions({ do: "capture", field: "expense.receipt" }, w.ctx())).toBe(true);
    expect(await runActions({ do: "capture", field: "='draft.' + 'photo'" }, w.ctx())).toBe(true);
    expect(open).toHaveBeenCalledTimes(2);
    off();
    expect(await runActions({ do: "capture", field: "expense.receipt" }, w.ctx())).toBe(true);
    expect(open).toHaveBeenCalledTimes(2);
  });
});
