import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { ResourceUpdatedNotificationSchema } from "@modelcontextprotocol/sdk/types.js";
import { testAgentToken, testIssuer } from "@ownwing/sdk/testing";
import { createApp } from "../src/app.js";
import { configFromEnv } from "../src/config.js";

const id = testIssuer("https://ownwing.example.com");
let app: ReturnType<typeof createApp>;

beforeEach(() => {
  const base = mkdtempSync(join(tmpdir(), "pomodoro-mcp-"));
  const env = { POMODORO_PUBLIC_URL: "https://pomodoro.example.com", POMODORO_DATA: join(base, "data"), POMODORO_USERS: join(base, "users"), OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey };
  app = createApp(configFromEnv(env));
});

afterEach(() => app.pomodoro.close());

/** An agent connected the way the gateway connects: its exchanged token for `pomodoro`. */
async function agent(o: { scope?: string; access?: "read" | "write"; sub?: string; usr?: string } = {}) {
  const token = testAgentToken(id, { audience: "pomodoro", scope: o.scope ?? "use", access: o.access ?? "write", ...(o.sub ? { sub: o.sub } : {}), claims: { usr: o.usr ?? "ana", name: "Ana" } });
  const client = new Client({ name: "agent", version: "1" });
  const updated: string[] = [];
  client.setNotificationHandler(ResourceUpdatedNotificationSchema, (n) => void updated.push(n.params.uri));
  const transport = new StreamableHTTPClientTransport(new URL("https://pomodoro.example.com/mcp"), {
    fetch: ((u: string | URL, init?: RequestInit) => {
      const headers = new Headers(init?.headers);
      headers.set("authorization", `Bearer ${token}`);
      return app.request(new Request(u, { ...init, headers }));
    }) as typeof fetch,
  });
  await client.connect(transport);
  const call = async (name: string, args: Record<string, unknown> = {}) => {
    const r = await client.callTool({ name, arguments: args });
    // a schema refusal (the SDK checks the input first) has no structured error: "invalid_input"
    return { error: r.isError ? ((r.structuredContent as { error?: { code: string } } | undefined)?.error?.code ?? "invalid_input") : null, data: r.structuredContent as any };
  };
  return { client, call, updated };
}

describe("Pomodoro's MCP server", () => {
  it("is closed to anyone without the gateway's token", async () => {
    const post = (headers: Record<string, string>) => app.request("/mcp", { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream", ...headers }, body: "{}" });
    expect((await post({})).status).toBe(401);
    const plain = id.sign({ sub: "owner", aud: "pomodoro", usr: "ana", auth_time: 1, amr: ["device"], scope: "use" });
    expect((await post({ authorization: `Bearer ${plain}` })).status).toBe(401);
    expect((await post({ authorization: `Bearer ${testAgentToken(id, { audience: "files" })}` })).status).toBe(401);
  });

  it("lists plain tools with annotations and schemas", async () => {
    const { client } = await agent();
    const { tools } = await client.listTools();
    expect(tools.map((t) => t.name).sort()).toEqual(["add_task", "complete_task", "extend", "list_tasks", "pause", "reset", "resume", "skip", "start", "status"]);
    const by = Object.fromEntries(tools.map((t) => [t.name, t]));
    expect(by.status!.annotations?.readOnlyHint).toBe(true);
    expect(by.list_tasks!.annotations?.readOnlyHint).toBe(true);
    expect(by.add_task!.annotations).toMatchObject({ readOnlyHint: false, destructiveHint: false });
    expect(by.complete_task!.annotations).toMatchObject({ idempotentHint: true });
    expect(by.add_task!.inputSchema.properties).toHaveProperty("estimate");
    expect(by.status!.outputSchema).toBeTruthy();
    await client.close();
  });

  it("runs the timer: start, pause, resume, extend, skip, reset", async () => {
    const { client, call } = await agent();
    expect((await call("status")).data).toMatchObject({ phase: "focus", status: "idle", remainingSeconds: 1500, totalSeconds: 1500, round: 0, longEvery: 4, next: "short", currentTask: null, today: { pomodoros: 0, goal: 8 } });
    const started = (await call("start")).data;
    expect(started.status).toBe("running");
    expect(Date.parse(started.endsAt)).toBeGreaterThan(Date.now());
    expect((await call("pause")).data.status).toBe("paused");
    expect((await call("resume")).data.status).toBe("running");
    expect((await call("extend", { minutes: 10 })).data.totalSeconds).toBe(35 * 60);
    expect((await call("extend", { minutes: 16 })).error).toBe("invalid_input");
    expect((await call("skip")).data).toMatchObject({ phase: "short", status: "idle" });
    await call("start");
    expect((await call("reset")).data).toMatchObject({ phase: "short", status: "idle", remainingSeconds: 300 });
    await client.close();
  });

  it("adds, lists, completes and reads tasks", async () => {
    const { client, call } = await agent();
    const a = await call("add_task", { title: "Write the report", estimate: 3, current: true });
    expect(a.error).toBeNull();
    const task = a.data.task;
    expect(task).toMatchObject({ title: "Write the report", estimate: 3, done: 0, completed: false, current: true, uri: `ownwing://pomodoro/task/${task.id}` });
    expect((await call("status")).data.currentTask.title).toBe("Write the report");
    expect((await call("add_task", { title: " " })).error).toBe("invalid_arguments");
    await call("add_task", { title: "Second" });
    expect((await call("list_tasks")).data.tasks.map((t: any) => t.title)).toEqual(["Write the report", "Second"]);
    const done = await call("complete_task", { id: task.id });
    expect(done.data.task).toMatchObject({ completed: true, current: false });
    expect((await call("list_tasks")).data.tasks.map((t: any) => t.title)).toEqual(["Second"]);
    expect((await call("list_tasks", { completed: true })).data.tasks).toHaveLength(2);
    expect((await call("complete_task", { id: task.id, completed: false })).data.task.completed).toBe(false);
    expect((await call("complete_task", { id: "nope" })).error).toBe("not_found");
    const r = await client.readResource({ uri: task.uri });
    expect(JSON.parse((r.contents[0] as { text: string }).text)).toMatchObject({ id: task.id, title: "Write the report" });
    await expect(client.readResource({ uri: "ownwing://pomodoro/task/nope" })).rejects.toThrow();
    await client.close();
  });

  it("keeps people apart", async () => {
    const ana = await agent();
    const sam = await agent({ usr: "sam", sub: "u_abcdefgh23" });
    const mine = (await ana.call("add_task", { title: "Private" })).data.task;
    await ana.call("start");
    expect((await sam.call("list_tasks")).data.tasks).toEqual([]);
    expect((await sam.call("status")).data.status).toBe("idle");
    expect((await sam.call("complete_task", { id: mine.id })).error).toBe("not_found");
    await expect(sam.client.readResource({ uri: mine.uri })).rejects.toThrow();
  });

  it("needs write access to change anything, and the use role for everything", async () => {
    const reader = await agent({ access: "read" });
    expect((await reader.call("start")).error).toBe("forbidden");
    expect((await reader.call("add_task", { title: "x" })).error).toBe("forbidden");
    expect((await reader.call("status")).error).toBeNull();
    const stranger = await agent({ scope: "other" });
    expect((await stranger.call("status")).error).toBe("forbidden");
  });

  it("tells an agent watching a task when it changes", async () => {
    const { client, call, updated } = await agent();
    const task = (await call("add_task", { title: "A" })).data.task;
    await client.subscribeResource({ uri: task.uri });
    await call("complete_task", { id: task.id });
    await new Promise((r) => setTimeout(r, 50));
    expect(updated).toEqual([task.uri]);
    await client.close();
  });
});
