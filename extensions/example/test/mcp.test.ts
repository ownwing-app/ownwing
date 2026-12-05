import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { ResourceUpdatedNotificationSchema } from "@modelcontextprotocol/sdk/types.js";
import { testAgentToken, testIssuer } from "@ownwing/sdk/testing";
import { createApp } from "../src/app.js";
import { configFromEnv } from "../src/config.js";

const id = testIssuer("https://id.example.com");
let app: ReturnType<typeof createApp>;

beforeEach(() => {
  const base = mkdtempSync(join(tmpdir(), "links-mcp-"));
  const env = { LINKS_PUBLIC_URL: "https://links.example.com", LINKS_DATA: join(base, "data"), LINKS_USERS: join(base, "users"), OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey };
  app = createApp(configFromEnv(env));
});

/** An agent connected the way the gateway connects: its exchanged token for `links`. */
async function agent(o: { scope?: string; access?: "read" | "write"; sub?: string; usr?: string } = {}) {
  const token = testAgentToken(id, { audience: "links", scope: o.scope ?? "view edit", access: o.access ?? "write", ...(o.sub ? { sub: o.sub } : {}), claims: { usr: o.usr ?? "ana", name: "Ana" } });
  const client = new Client({ name: "agent", version: "1" });
  const updated: string[] = [];
  client.setNotificationHandler(ResourceUpdatedNotificationSchema, (n) => void updated.push(n.params.uri));
  const transport = new StreamableHTTPClientTransport(new URL("https://links.example.com/mcp"), {
    fetch: ((u: string | URL, init?: RequestInit) => {
      const headers = new Headers(init?.headers);
      headers.set("authorization", `Bearer ${token}`);
      return app.request(new Request(u, { ...init, headers }));
    }) as typeof fetch,
  });
  await client.connect(transport);
  const call = async (name: string, args: Record<string, unknown> = {}) => {
    const r = await client.callTool({ name, arguments: args });
    return { error: r.isError ? (r.structuredContent as { error: { code: string } }).error.code : null, data: r.structuredContent as any };
  };
  return { client, call, updated };
}

describe("Links' MCP server", () => {
  it("is closed to anyone without the gateway's token", async () => {
    const post = (headers: Record<string, string>) => app.request("/mcp", { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream", ...headers }, body: "{}" });
    expect((await post({})).status).toBe(401);
    const plain = id.sign({ sub: "owner", aud: "links", usr: "ana", auth_time: 1, amr: ["device"], scope: "view" });
    expect((await post({ authorization: `Bearer ${plain}` })).status).toBe(401);
    expect((await post({ authorization: `Bearer ${testAgentToken(id, { audience: "files" })}` })).status).toBe(401);
  });

  it("lists plain tools with annotations and schemas", async () => {
    const { client } = await agent();
    const { tools } = await client.listTools();
    expect(tools.map((t) => t.name).sort()).toEqual(["add", "delete", "list", "search", "update"]);
    const by = Object.fromEntries(tools.map((t) => [t.name, t]));
    expect(by.search!.annotations?.readOnlyHint).toBe(true);
    expect(by.add!.annotations).toMatchObject({ readOnlyHint: false, destructiveHint: false });
    expect(by.delete!.annotations).toMatchObject({ destructiveHint: true, idempotentHint: true });
    expect(by.search!.inputSchema.properties).toHaveProperty("query");
    expect(by.search!.inputSchema.properties).toHaveProperty("limit");
    expect(by.search!.outputSchema).toBeTruthy();
    await client.close();
  });

  it("adds, searches, lists, updates, reads and deletes", async () => {
    const { client, call } = await agent();
    const a = await call("add", { title: "OwnWing", url: "https://ownwing.app" });
    expect(a.error).toBeNull();
    const link = a.data.link;
    expect(link).toMatchObject({ title: "OwnWing", url: "https://ownwing.app/", list: "mine", uri: `ownwing://links/link/${link.id}` });
    expect(link.addedBy).toContain("Claude Code");
    await call("add", { title: "Hono", url: "https://hono.dev", list: "shared" });
    expect((await call("search", { query: "own" })).data.results.map((r: any) => r.title)).toEqual(["OwnWing"]);
    expect((await call("search", { query: "", limit: 1 })).data.results).toHaveLength(1);
    expect((await call("search", { query: "hono" })).data.results[0].list).toBe("shared");
    expect((await call("list")).data.links).toHaveLength(1);
    expect((await call("list", { list: "shared" })).data.links).toHaveLength(1);

    const u = await call("update", { id: link.id, title: "OwnWing home" });
    expect(u.data.link.title).toBe("OwnWing home");
    const r = await client.readResource({ uri: link.uri });
    expect(JSON.parse((r.contents[0] as { text: string }).text)).toMatchObject({ id: link.id, title: "OwnWing home" });
    await expect(client.readResource({ uri: "ownwing://links/link/nope" })).rejects.toThrow();

    expect((await call("delete", { id: link.id })).data).toEqual({ deleted: link.id });
    expect((await call("delete", { id: link.id })).error).toBe("not_found");
    expect((await call("list")).data.links).toEqual([]);
    await client.close();
  });

  it("refuses bad addresses", async () => {
    const { call } = await agent();
    expect((await call("add", { title: "x", url: "javascript:alert(1)" })).error).toBe("invalid_arguments");
    const l = (await call("add", { title: "x", url: "https://example.com" })).data.link;
    expect((await call("update", { id: l.id, url: "ftp://example.com" })).error).toBe("invalid_arguments");
  });

  it("keeps people apart", async () => {
    const ana = await agent();
    const sam = await agent({ usr: "sam", sub: "u_abcdefgh23", scope: "view" });
    const mine = (await ana.call("add", { title: "Private", url: "https://example.com/p" })).data.link;
    expect((await sam.call("list")).data.links).toEqual([]);
    expect((await sam.call("search", { query: "private" })).data.results).toEqual([]);
    expect((await sam.call("delete", { id: mine.id })).error).toBe("not_found");
    await expect(sam.client.readResource({ uri: mine.uri })).rejects.toThrow();
  });

  it("needs write access, and the Edit role for the shared links", async () => {
    const reader = await agent({ access: "read" });
    expect((await reader.call("add", { title: "x", url: "https://example.com" })).error).toBe("forbidden");
    expect((await reader.call("list")).error).toBeNull();
    const viewer = await agent({ usr: "sam", sub: "u_abcdefgh23", scope: "view" });
    expect((await viewer.call("add", { title: "x", url: "https://example.com", list: "shared" })).error).toBe("forbidden");
    expect((await viewer.call("add", { title: "mine", url: "https://example.com" })).error).toBeNull();
    const editor = await agent();
    const shared = (await editor.call("add", { title: "all", url: "https://example.com/a", list: "shared" })).data.link;
    expect((await viewer.call("update", { id: shared.id, title: "no" })).error).toBe("forbidden");
    expect((await viewer.call("delete", { id: shared.id })).error).toBe("forbidden");
    expect((await viewer.call("search", { query: "all" })).data.results).toHaveLength(1);
  });

  it("tells an agent watching a link when it changes", async () => {
    const { client, call, updated } = await agent();
    const link = (await call("add", { title: "A", url: "https://example.com/a" })).data.link;
    await client.subscribeResource({ uri: link.uri });
    await call("update", { id: link.id, title: "B" });
    await new Promise((r) => setTimeout(r, 50));
    expect(updated).toEqual([link.uri]);
    await call("delete", { id: link.id });
    await new Promise((r) => setTimeout(r, 50));
    expect(updated).toEqual([link.uri, link.uri]);
    await client.close();
  });
});
