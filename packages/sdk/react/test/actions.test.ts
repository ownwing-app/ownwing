import { describe, expect, it } from "vitest";
import type { Action } from "@ownwing/sdk/ui";
import { runActions } from "../src/runtime/actions.ts";
import { tick, world } from "./helpers.ts";

describe("actions: set", () => {
  it("sets a state path, creating maps on the way, and several values together", async () => {
    const w = world(() => ({ body: null }), { state: { n: 1 } });
    await runActions({ do: "set", state: "draft.start", value: "=1 + 1" }, w.ctx());
    expect(w.ctrl.getSnapshot().state).toEqual({ n: 1, draft: { start: 2 } });
    await runActions({ do: "set", values: { n: "=state.n + 10", "draft.end": "x" } }, w.ctx());
    expect(w.ctrl.getSnapshot().state).toEqual({ n: 11, draft: { start: 2, end: "x" } });
  });
  it("runs a list in order, each seeing what the one before set", async () => {
    const w = world(() => ({ body: null }), { state: { n: 0 } });
    await runActions([{ do: "set", state: "n", value: 1 }, { do: "set", state: "n", value: "=state.n + 1" }, { do: "set", state: "m", value: "=state.n * 10" }], w.ctx());
    expect(w.ctrl.getSnapshot().state).toMatchObject({ n: 2, m: 20 });
  });
  it("skips an action whose if is falsy, and reads event, item and form from the block's place", async () => {
    const w = world(() => ({ body: null }));
    await runActions([{ do: "set", state: "a", value: 1, if: "=false" }, { do: "set", state: "b", value: "=event.dx + item.k + form.f" }], w.ctx({ event: { dx: 1 }, item: { k: 2 }, form: { f: 3 } }));
    expect(w.ctrl.getSnapshot().state).toEqual({ b: 6 });
  });
  it("makes the changes animate for the animation's duration", async () => {
    const w = world(() => ({ body: null }));
    await runActions({ do: "set", state: "a", value: 1, animate: { type: "spring", duration: 40 } }, w.ctx());
    expect(w.ctrl.getSnapshot().animating).toEqual({ type: "spring", duration: 40 });
    await tick(150);
    expect(w.ctrl.getSnapshot().animating).toBeNull();
  });
});

describe("actions: http", () => {
  it("calls the extension with its headers and evaluated body, then refreshes, then runs then with result", async () => {
    const w = world((c) => (c.method === "PATCH" ? { body: { ok: true } } : { body: { items: [1] } }), { data: { events: { url: "/api/events", select: "items" } } });
    w.ctrl.start();
    await tick();
    const ok = await runActions(
      { do: "http", method: "PATCH", path: "='/api/events/' + item.id", body: { start: "=event.t", nested: { n: "=1 + 1" } }, refresh: ["events"], then: { do: "set", state: "got", value: "=result.body.ok" } },
      w.ctx({ item: { id: "e1" }, event: { t: "x" } }),
    );
    expect(ok).toBe(true);
    const patch = w.calls.find((c) => c.method === "PATCH")!;
    expect(patch.url).toBe("/api/events/e1");
    expect(patch.body).toEqual({ start: "x", nested: { n: 2 } });
    expect(patch.headers).toMatchObject({ "X-OwnWing-UI": "1", "X-OwnWing-Platform": "web", "Accept-Language": "en-US", "X-OwnWing-Time-Zone": "UTC" });
    expect(w.calls.filter((c) => c.url === "/api/events")).toHaveLength(2); // the first fetch and the refresh
    expect(w.ctrl.getSnapshot().state.got).toBe(true);
  });
  it("sets busy while it runs and ignores a second tap on the same block", async () => {
    let release!: () => void;
    const gate = new Promise<void>((r) => (release = r));
    const w = world(() => ({ body: { ok: true } }), { state: { busy: false } });
    const slow = w.client.request.bind(w.client);
    w.client.request = async (...a) => (await gate, slow(...a));
    const act: Action = { do: "http", path: "/api/x", busy: "busy" };
    const first = runActions(act, w.ctx());
    await tick();
    expect(w.ctrl.getSnapshot().state.busy).toBe(true);
    expect(await runActions(act, w.ctx())).toBe(false);
    release();
    await first;
    expect(w.ctrl.getSnapshot().state.busy).toBe(false);
    expect(w.calls).toHaveLength(1);
  });
  it("on failure runs catch with result and stops the list", async () => {
    const w = world(() => ({ status: 422, body: { error: "Nope" } }), { state: { after: false } });
    const ok = await runActions([{ do: "http", path: "/api/x", catch: { do: "toast", message: "=result.body.error", style: "error" } }, { do: "set", state: "after", value: true }], w.ctx());
    expect(ok).toBe(false);
    expect(w.events).toEqual(["toast error Nope"]);
    expect(w.ctrl.getSnapshot().state.after).toBe(false);
  });
  it("without catch, a toast says the extension's message, else the renderer's own", async () => {
    const w = world((c) => (c.url === "/api/a" ? { status: 400, body: { error: "Too long" } } : { status: 500 }));
    await runActions({ do: "http", path: "/api/a" }, w.ctx());
    await runActions({ do: "http", path: "/api/b" }, w.ctx());
    expect(w.events).toEqual(["toast error Too long", "toast error Something went wrong"]);
  });
  it("says it couldn't reach the app when there is no connection, and marks the app offline", async () => {
    const w = world(() => "network");
    await runActions({ do: "http", path: "/api/x" }, w.ctx());
    expect(w.events[0]).toBe("toast error Couldn't reach Demo");
    expect(w.connectivity.offline).toBe(true);
  });
  it("offline, an http other than GET fails at once with 'You're offline' and sends nothing", async () => {
    const w = world(() => ({ body: {} }));
    w.connectivity.offline = true;
    expect(await runActions({ do: "http", path: "/api/x", method: "POST" }, w.ctx())).toBe(false);
    expect(w.calls).toHaveLength(0);
    expect(w.events).toEqual(["toast error You're offline"]);
  });
  it("refuses a path on another host", async () => {
    const w = world(() => ({ body: {} }));
    for (const path of ["https://evil.example/x", "//evil.example/x", "api/x", "/\\evil"]) expect(await runActions({ do: "http", path }, w.ctx())).toBe(false);
    expect(w.calls).toHaveLength(0);
  });
  it("draws the answer in place with replace", async () => {
    const w = world(() => ({ body: { version: 1, body: { type: "spacer" } } }));
    await runActions({ do: "http", path: "/api/x", replace: true }, w.ctx());
    expect(w.events).toContain("replace");
  });
  it("sends multipart bodies with the files the form's fields hold", async () => {
    const { fileKey, fileRegistry } = await import("../src/runtime/actions.ts");
    const file = new File(["abc"], "a.txt", { type: "text/plain" });
    const desc = { name: "a.txt", size: 3, type: "text/plain" };
    fileRegistry.set(fileKey(desc), file);
    const w = world(() => ({ body: {} }));
    await runActions({ do: "http", path: "/api/up", encoding: "multipart", body: { doc: "=form.doc", title: "T" } }, w.ctx({ form: { doc: [desc] } }));
    const fd = w.calls[0]!.body as FormData;
    expect(fd).toBeInstanceOf(FormData);
    expect((fd.get("doc") as File).name).toBe("a.txt");
    expect(fd.get("title")).toBe("T");
  });
  it("asks for a step-up first when stepUp is set, and again after a 403 that demands one", async () => {
    const w = world(() => ({ body: {} }));
    await runActions({ do: "http", path: "/api/x", stepUp: true, reason: "Because" }, w.ctx());
    expect(w.events).toEqual(["stepUp"]);
    expect(w.calls).toHaveLength(1);
    let first = true;
    const w2 = world(() => (first ? ((first = false), { status: 403, body: { stepUp: true } }) : { body: {} }));
    let n = 0;
    const real = w2.client.request.bind(w2.client);
    w2.client.request = (p, i) => (n++, real(p, i));
    await runActions({ do: "http", path: "/api/x" }, w2.ctx());
    expect(w2.events).toEqual(["stepUp"]);
    expect(n).toBe(2);
  });
  it("stops quietly when the step-up round trip started (the page is leaving)", async () => {
    const w = world(() => ({ body: {} }));
    w.stepUpAnswer.value = false;
    expect(await runActions({ do: "http", path: "/api/x", stepUp: true }, w.ctx())).toBe(false);
    expect(w.calls).toHaveLength(0);
  });
});

describe("actions: the others", () => {
  it("navigate goes to a path on this app with its presentation, never to another host", async () => {
    const w = world(() => ({ body: {} }));
    await runActions([{ do: "navigate", to: "='/api/ui/t/' + item.id", present: "sheet" }, { do: "navigate", to: "/api/ui/next" }], w.ctx({ item: { id: "7" } }));
    expect(w.events).toEqual(["navigate sheet /api/ui/t/7", "navigate push /api/ui/next"]);
    expect(await runActions({ do: "navigate", to: "https://evil.example" }, w.ctx())).toBe(false);
  });
  it("back, toast, copy (with its toast), scroll and share go to the host", async () => {
    const w = world(() => ({ body: {} }));
    await runActions([{ do: "back" }, { do: "toast", message: "Hi", style: "success" }, { do: "copy", text: "=1 + 1", toast: "Copied" }, { do: "scroll", to: "top" }, { do: "share", text: "t", url: "https://example.com" }], w.ctx());
    expect(w.events).toEqual(["back", "toast success Hi", "copy 2", "toast info Copied", "scroll top", 'share {"text":"t","url":"https://example.com"}']);
  });
  it("open takes https only", async () => {
    const w = world(() => ({ body: {} }));
    await runActions([{ do: "open", url: "https://example.com/a" }, { do: "open", url: "javascript:alert(1)" }, { do: "open", url: "http://example.com" }], w.ctx());
    expect(w.events).toEqual(["open https://example.com/a"]);
  });
  it("haptic does nothing on the web; an unknown action does nothing and doesn't stop the list", async () => {
    const w = world(() => ({ body: {} }));
    const ok = await runActions([{ do: "haptic", style: "success" }, { do: "teleport" } as unknown as Action, { do: "toast", message: "after" }], w.ctx());
    expect(ok).toBe(true);
    expect(w.events).toEqual(["toast info after"]);
  });
  it("confirm runs then only when confirmed; cancelling stops quietly", async () => {
    const w = world(() => ({ body: {} }));
    const act: Action = { do: "confirm", title: "Sure?", then: { do: "toast", message: "done" } };
    w.confirmAnswer.value = false;
    expect(await runActions(act, w.ctx())).toBe(false);
    expect(w.events).toEqual(["confirm Sure?"]);
    w.confirmAnswer.value = true;
    await runActions(act, w.ctx());
    expect(w.events).toEqual(["confirm Sure?", "confirm Sure?", "toast info done"]);
  });
  it("confirm with stepUp asks for the check after the confirmation, and a refused check stops", async () => {
    const w = world(() => ({ body: {} }));
    w.stepUpAnswer.value = false;
    expect(await runActions({ do: "confirm", title: "Delete?", stepUp: true, reason: "r", then: { do: "toast", message: "gone" } }, w.ctx())).toBe(false);
    expect(w.events).toEqual(["confirm Delete?", "stepUp"]);
  });
  it("refresh and more go to the screen's sources", async () => {
    const w = world((c) => ({ body: { items: [1, 2], next: c.url.includes("cursor") ? null : "c1" } }), { data: { l: { url: "/api/l", page: { items: "items", next: "next", param: "cursor" } } } });
    w.ctrl.start();
    await tick();
    await runActions({ do: "more", source: "l" }, w.ctx());
    expect(w.ctrl.getSnapshot().data.l).toEqual([1, 2, 1, 2]);
    expect(w.ctrl.getSnapshot().status.l!.more).toBe(false);
    await runActions({ do: "refresh", sources: ["l"] }, w.ctx());
    expect(w.ctrl.getSnapshot().data.l).toEqual([1, 2]); // a refresh starts again at the first page
    w.ctrl.stop();
  });
});
