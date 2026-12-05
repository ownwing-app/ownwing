import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { ResourceTemplate } from "@modelcontextprotocol/sdk/server/mcp.js";
import { ToolError, createMcpHandler, contextOf, ownwingTool, parseResourceUri, resourceUri, Subscriptions, type AgentContext } from "@ownwing/sdk/mcp";
import { z } from "zod";
import type { Config } from "./config.js";
import { cleanUrl, type Link, type Storage } from "./storage.js";

/**
 * Links' MCP server, for coding agents (tools/agent/design/mcp.md § 5; manifest `mcp`). The OwnWing MCP
 * gateway calls it with a token it traded OwnWing ID for (this app's audience, the person's roles, `access`
 * read or write, `act` the agent); `@ownwing/sdk/mcp` checks it and shapes the tools. Tools are plain
 * (`search`, `list`, `add`, `update`, `delete`); the gateway shows them as `links_search`, …
 * Every tool takes `list`: "mine" (their own links, the default) or "shared" (everyone's; changing it needs the Edit role).
 */

const APP = "links";
const LIST = z.enum(["mine", "shared"]).default("mine").describe('"mine": their own links (default). "shared": the household\'s links.');

type Which = "mine" | "shared";
type Shown = { id: string; title: string; url: string; list: Which; addedBy: string; addedAt: string; uri: string };

const show = (l: Link, list: Which): Shown => ({ id: l.id, title: l.title, url: l.url, list, addedBy: l.addedBy, addedAt: l.addedAt, uri: resourceUri(APP, "link", l.id) });
const SHOWN = z.object({ id: z.string(), title: z.string(), url: z.string(), list: z.enum(["mine", "shared"]), addedBy: z.string(), addedAt: z.string(), uri: z.string() });

/** The links of one list as `ctx` sees them. */
function listFor(ctx: AgentContext, storage: Storage, which: Which): { list: "shared" | { usr: string }; links: Link[] } {
  if (!ctx.usr) throw new ToolError("forbidden", "Links needs the person's username.");
  const list = which === "shared" ? ("shared" as const) : { usr: ctx.usr };
  return { list, links: storage.read(list) };
}

function mayChange(ctx: AgentContext, which: Which) {
  if (which === "shared" && !ctx.scopes.includes("edit")) throw new ToolError("forbidden", 'Changing the shared links needs the "edit" role in Links.');
}

/** The link `id` in either list this person sees: where it is, and it. */
function find(ctx: AgentContext, storage: Storage, id: string): { which: Which; link: Link } | null {
  for (const which of ["mine", "shared"] as const) {
    const link = listFor(ctx, storage, which).links.find((l) => l.id === id);
    if (link) return { which, link };
  }
  return null;
}

/**
 * The endpoint at the manifest's `mcp.path` and the hook that tells watching agents a link changed.
 * `notify` goes in `Storage`'s `onChange`.
 */
export function createLinksMcp(config: Config, storage: Storage) {
  const subscriptions = new Subscriptions();
  const { publicKey, issuer, clientId } = config.signIn;

  const build = (): McpServer => {
    const server = new McpServer({ name: "links", version: "0.1.0" }, { instructions: "Links: bookmarks. Your own (list \"mine\") and the household's (list \"shared\")." });
    const tool = <In extends Record<string, unknown>, Out extends Record<string, unknown>>(def: Parameters<typeof ownwingTool<In, Out>>[1]) => ownwingTool(server, { role: "view", ...def });

    tool<{ query: string; limit?: number }, { results: Shown[] }>({
      name: "search",
      title: "Search links",
      description: "Search the person's own links and the shared ones by words in the title or address. An empty query lists the newest.",
      access: "read",
      inputSchema: { query: z.string().max(200).describe("Words to look for"), limit: z.number().int().min(1).max(50).optional().describe("At most this many results (default 10)") },
      outputSchema: { results: z.array(SHOWN) },
      run: ({ query, limit }, ctx) => {
        const words = query.toLowerCase().split(/\s+/).filter(Boolean);
        const all = (["mine", "shared"] as const).flatMap((w) => listFor(ctx, storage, w).links.map((l) => show(l, w)));
        const hits = all.filter((l) => words.every((w) => `${l.title} ${l.url}`.toLowerCase().includes(w)));
        return { results: hits.slice(0, limit ?? 10) };
      },
    });

    tool<{ list?: Which }, { links: Shown[] }>({
      name: "list",
      title: "List links",
      description: "Every link in one list, newest first.",
      access: "read",
      inputSchema: { list: LIST.optional() },
      outputSchema: { links: z.array(SHOWN) },
      run: ({ list }, ctx) => {
        const which = list ?? "mine";
        return { links: listFor(ctx, storage, which).links.map((l) => show(l, which)) };
      },
    });

    tool<{ title: string; url: string; list?: Which }, { link: Shown }>({
      name: "add",
      title: "Add a link",
      description: "Add a link (an http or https address with a title) to the person's own links, or to the shared ones with the Edit role.",
      access: "write",
      inputSchema: { title: z.string().min(1).max(200), url: z.string().max(2000).describe("An http(s) address"), list: LIST.optional() },
      outputSchema: { link: SHOWN },
      targets: (_a, r) => [r.link.uri],
      run: ({ title, url, list }, ctx) => {
        const which = list ?? "mine";
        mayChange(ctx, which);
        const clean = cleanUrl(url);
        if (!clean || !title.trim()) throw new ToolError("invalid_arguments", "Give it a title and an http(s) address.");
        const { list: where } = listFor(ctx, storage, which);
        return { link: show(storage.add(where, { title: title.trim().slice(0, 200), url: clean, addedBy: `${ctx.claims.name ?? ctx.usr} (${ctx.agent.name ?? "an agent"})` }), which) };
      },
    });

    tool<{ id: string; title?: string; url?: string }, { link: Shown }>({
      name: "update",
      title: "Change a link",
      description: "Change a link's title or address, by its id (from search or list).",
      access: "write",
      idempotent: true,
      inputSchema: { id: z.string().max(64), title: z.string().min(1).max(200).optional(), url: z.string().max(2000).optional() },
      outputSchema: { link: SHOWN },
      targets: ({ id }) => [resourceUri(APP, "link", id)],
      run: ({ id, title, url }, ctx) => {
        const hit = find(ctx, storage, id);
        if (!hit) throw new ToolError("not_found", "No such link.");
        mayChange(ctx, hit.which);
        const clean = url === undefined ? undefined : cleanUrl(url);
        if (clean === null) throw new ToolError("invalid_arguments", "The address must be http or https.");
        const { list } = listFor(ctx, storage, hit.which);
        const changed = storage.update(list, id, { ...(title !== undefined ? { title: title.trim().slice(0, 200) } : {}), ...(clean !== undefined ? { url: clean } : {}) });
        return { link: show(changed!, hit.which) };
      },
    });

    tool<{ id: string }, { deleted: string }>({
      name: "delete",
      title: "Delete a link",
      description: "Delete a link by its id. This cannot be undone.",
      access: "write",
      destructive: true,
      idempotent: true,
      inputSchema: { id: z.string().max(64) },
      outputSchema: { deleted: z.string() },
      targets: ({ id }) => [resourceUri(APP, "link", id)],
      run: ({ id }, ctx) => {
        const hit = find(ctx, storage, id);
        if (!hit) throw new ToolError("not_found", "No such link.");
        mayChange(ctx, hit.which);
        storage.remove(listFor(ctx, storage, hit.which).list, id);
        return { deleted: id };
      },
    });

    // ownwing://links/link/<id>: one link, as JSON
    server.registerResource(
      "link",
      new ResourceTemplate(`ownwing://${APP}/link/{id}`, { list: undefined }),
      { title: "A link", description: "One link, by id: its title, address and who added it.", mimeType: "application/json" },
      (uri, _vars, extra) => {
        const ctx = contextOf(extra);
        const parsed = parseResourceUri(uri.href, APP);
        const hit = parsed?.kind === "link" ? find(ctx, storage, parsed.id) : null;
        if (!hit) throw new ToolError("not_found", "No such link.");
        return { contents: [{ uri: uri.href, mimeType: "application/json", text: JSON.stringify(show(hit.link, hit.which)) }] };
      },
    );
    return server;
  };

  const handler = createMcpHandler({
    publicKey: publicKey!,
    issuer,
    audience: clientId,
    create: build,
    subscriptions,
    canSee: (ctx, uri) => {
      const parsed = parseResourceUri(uri, APP);
      return !!parsed && parsed.kind === "link" && find(ctx, storage, parsed.id) !== null;
    },
  });

  return {
    handle: handler.handle,
    close: handler.close,
    subscriptions,
    /** Storage's `onChange`: tell the agents watching this link. */
    notify: (change: { list: "shared" | { usr: string }; id: string; op: "add" | "update" | "delete" }) => {
      const uri = resourceUri(APP, "link", change.id);
      const owner = change.list === "shared" ? null : { usr: change.list.usr };
      void subscriptions.publish(uri, owner).then(() => (change.op === "delete" ? subscriptions.gone(uri) : undefined));
    },
  };
}
