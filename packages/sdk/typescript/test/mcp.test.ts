import { describe, expect, it } from "vitest";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { ResourceUpdatedNotificationSchema } from "@modelcontextprotocol/sdk/types.js";
import { z } from "zod";
import { Subscriptions, ToolError, bearerToken, createMcpHandler, ownwingTool, parseResourceUri, resourceUri, verifyAgentToken } from "../src/mcp.js";
import { testAgentToken, testIssuer } from "../src/testing.js";

const withToken = (u: string | URL, init: RequestInit | undefined, token: string) => {
  const headers = new Headers(init?.headers);
  headers.set("authorization", `Bearer ${token}`);
  return new Request(u, { ...init, headers });
};
const id = testIssuer();
const opts = { publicKey: id.publicKey, issuer: id.issuer, audience: "notes" };

describe("verifyAgentToken", () => {
  it("accepts the gateway's exchanged token, again and again", () => {
    const t = testAgentToken(id, { audience: "notes", access: "read", agent: "ag_abc" });
    for (let i = 0; i < 3; i++) {
      const r = verifyAgentToken(t, opts);
      expect(r.ok).toBe(true);
      if (r.ok) expect(r.context).toMatchObject({ sub: "owner", access: "read", scopes: ["view", "edit"], agent: { id: "ag_abc", name: "Claude Code" } });
    }
  });

  const refused = (token: string, why: string) => expect(verifyAgentToken(token, opts)).toEqual({ ok: false, reason: why });

  it("refuses what is not for this app, this agent flow or this moment", () => {
    refused(testAgentToken(id, { audience: "other" }), "wrong audience");
    refused(testAgentToken(id, { audience: "notes", now: 1000 }), "expired");
    refused(testAgentToken(id, { audience: "notes", claims: { act: undefined } }), "not a coding agent's token");
    refused(testAgentToken(id, { audience: "notes", claims: { act: { sub: "owner" } } }), "not a coding agent's token");
    refused(testAgentToken(id, { audience: "notes", claims: { access: "admin" } }), "no access level");
    refused(testAgentToken(id, { audience: "notes", claims: { access: undefined } }), "no access level");
    refused(testAgentToken(id, { audience: "notes", claims: { iss: "https://evil.example.com" } }), "wrong issuer");
    refused(testAgentToken(testIssuer(), { audience: "notes" }), "bad signature");
    refused("nonsense", "malformed");
  });

  it("reads a bearer header", () => {
    expect(bearerToken("Bearer a.b.c")).toBe("a.b.c");
    expect(bearerToken("Basic abc")).toBeNull();
    expect(bearerToken(null)).toBeNull();
  });
});

describe("resource addresses", () => {
  it("round-trip", () => {
    expect(resourceUri("notes", "note", "a b")).toBe("ownwing://notes/note/a%20b");
    expect(parseResourceUri("ownwing://notes/note/a%20b", "notes")).toEqual({ kind: "note", id: "a b" });
    expect(parseResourceUri("ownwing://other/note/1", "notes")).toBeNull();
    expect(parseResourceUri("ownwing://notes/note/1/2", "notes")).toBeNull();
  });
});

describe("an MCP server on the SDK", () => {
  const subs = new Subscriptions();
  const audits: unknown[] = [];
  const build = () => {
    const server = new McpServer({ name: "notes", version: "1" });
    ownwingTool<{ q: string }, { hits: string[] }>(server, {
      name: "search",
      title: "Search",
      description: "Search the notes.",
      access: "read",
      inputSchema: { q: z.string() },
      outputSchema: { hits: z.array(z.string()) },
      run: ({ q }) => ({ hits: [q] }),
    }, (_c, e) => audits.push(e));
    ownwingTool<{ id: string }, { ok: boolean }>(server, {
      name: "delete",
      title: "Delete",
      description: "Delete a note.",
      access: "write",
      destructive: true,
      idempotent: true,
      role: "edit",
      inputSchema: { id: z.string() },
      outputSchema: { ok: z.boolean() },
      targets: ({ id }) => [resourceUri("notes", "note", id)],
      run: ({ id }) => {
        if (id === "missing") throw new ToolError("not_found", "No such note.");
        if (id === "boom") throw new Error("secret detail");
        return { ok: true };
      },
    }, (_c, e) => audits.push(e));
    return server;
  };

  const connect = async (token: string) => {
    const h = createMcpHandler({ ...opts, create: build, subscriptions: subs });
    const client = new Client({ name: "agent", version: "1" });
    const transport = new StreamableHTTPClientTransport(new URL("http://notes.test/mcp"), {
      fetch: ((u: string | URL, init?: RequestInit) => h.handle(withToken(u, init, token))) as typeof fetch,
    });
    await client.connect(transport);
    return { client, h };
  };

  it("lists tools with OwnWing's annotations", async () => {
    const { client, h } = await connect(testAgentToken(id, { audience: "notes" }));
    const { tools } = await client.listTools();
    const by = Object.fromEntries(tools.map((t) => [t.name, t]));
    expect(by.search!.annotations).toMatchObject({ readOnlyHint: true, openWorldHint: false });
    expect(by.delete!.annotations).toMatchObject({ readOnlyHint: false, destructiveHint: true, idempotentHint: true });
    expect(by.search!.outputSchema).toBeTruthy();
    await client.close();
    await h.close();
  });

  it("answers structured results and error codes", async () => {
    const { client, h } = await connect(testAgentToken(id, { audience: "notes", access: "write" }));
    const ok = await client.callTool({ name: "search", arguments: { q: "milk" } });
    expect(ok.structuredContent).toEqual({ hits: ["milk"] });
    expect((await client.callTool({ name: "delete", arguments: { id: "1" } })).structuredContent).toEqual({ ok: true });
    const nf = await client.callTool({ name: "delete", arguments: { id: "missing" } });
    expect(nf.isError).toBe(true);
    expect(nf.structuredContent).toMatchObject({ error: { code: "not_found" } });
    const boom = await client.callTool({ name: "delete", arguments: { id: "boom" } });
    expect(JSON.stringify(boom)).not.toContain("secret detail");
    expect(boom.structuredContent).toMatchObject({ error: { code: "app_error" } });
    expect(audits).toContainEqual({ tool: "delete", targets: ["ownwing://notes/note/1"], result: "ok" });
    await client.close();
    await h.close();
  });

  it("keeps a read agent from writing, and a person without the role", async () => {
    const read = await connect(testAgentToken(id, { audience: "notes", access: "read" }));
    const r = await read.client.callTool({ name: "delete", arguments: { id: "1" } });
    expect(r.isError).toBe(true);
    expect(r.structuredContent).toMatchObject({ error: { code: "forbidden" } });
    expect((await read.client.callTool({ name: "search", arguments: { q: "x" } })).isError).toBeFalsy();
    await read.client.close();
    const viewer = await connect(testAgentToken(id, { audience: "notes", scope: "view" }));
    const v = await viewer.client.callTool({ name: "delete", arguments: { id: "1" } });
    expect(v.structuredContent).toMatchObject({ error: { code: "forbidden" } });
    await viewer.client.close();
  });

  it("is closed to anything but the gateway's token", async () => {
    const h = createMcpHandler({ ...opts, create: build });
    const post = (headers: Record<string, string>) => h.handle(new Request("http://notes.test/mcp", { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream", ...headers }, body: "{}" }));
    expect((await post({})).status).toBe(401);
    expect((await post({ authorization: "Bearer nonsense" })).status).toBe(401);
    expect((await post({ authorization: `Bearer ${testAgentToken(id, { audience: "other" })}` })).status).toBe(401);
    const plain = id.sign({ sub: "owner", aud: "notes", auth_time: 1, amr: ["device"], scope: "view" });
    expect((await post({ authorization: `Bearer ${plain}` })).status).toBe(401);
    await h.close();
  });

  it("tells a watching agent what changed, only its person's", async () => {
    const h = createMcpHandler({ ...opts, create: build, subscriptions: subs });
    const open = async (sub: string) => {
      const token = testAgentToken(id, { audience: "notes", sub });
      const client = new Client({ name: "agent", version: "1" });
      const seen: string[] = [];
      client.setNotificationHandler(ResourceUpdatedNotificationSchema, (n) => void seen.push(n.params.uri));
      await client.connect(new StreamableHTTPClientTransport(new URL("http://notes.test/mcp"), { fetch: ((u: string | URL, init?: RequestInit) => h.handle(withToken(u, init, token))) as typeof fetch }));
      return { client, seen };
    };
    const alice = await open("owner");
    const bob = await open("u_abcdefghij");
    const uri = "ownwing://notes/note/1";
    await alice.client.subscribeResource({ uri });
    await bob.client.subscribeResource({ uri });
    expect(subs.size).toBe(2);
    expect(await subs.publish(uri, "owner")).toBe(1);
    await new Promise((r) => setTimeout(r, 50));
    expect(alice.seen).toEqual([uri]);
    expect(bob.seen).toEqual([]);
    expect(await subs.publish(uri, { usr: "alice" })).toBe(2);
    subs.revoked("owner");
    expect(await subs.publish(uri, null)).toBe(1);
    await alice.client.unsubscribeResource({ uri });
    await bob.client.close();
    await alice.client.close();
    await h.close();
    expect(subs.size).toBe(0);
  });
});
