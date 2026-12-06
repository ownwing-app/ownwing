import type { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import type { AuthInfo } from "@modelcontextprotocol/sdk/server/auth/types.js";
import { WebStandardStreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/webStandardStreamableHttp.js";
import { SubscribeRequestSchema, UnsubscribeRequestSchema } from "@modelcontextprotocol/sdk/types.js";
import { type OwnWingClaims, scopesOf, verifyTokenSteps, type Spent } from "./token.js";

/**
 * An extension's MCP server (tools/agent/design/mcp.md § 5, apps/mcp/AGENTS.md): what the OwnWing MCP
 * gateway needs of it, on the official `@modelcontextprotocol/sdk`:
 *
 *  - `verifyAgentToken`: the token the gateway trades OwnWing ID for (audience your id, `act`, `access`)
 *  - `ownwingTool`: a tool with OwnWing's naming and annotations, `access` and role checks, error codes
 *  - `Subscriptions`: `resources/subscribe` kept per person, fed from your own events
 *  - `createMcpHandler`: Streamable HTTP with sessions, authenticated, for `app.all("/mcp", …)`
 *
 * Import it from `@ownwing/sdk/mcp`; `@modelcontextprotocol/sdk` and `zod` are yours to install.
 */

// ───────────── the gateway's token

/** The coding agent acting for the person (`act`). */
export type AgentActor = { id: string; name?: string };

/** What a verified agent call carries into your tools. */
export type AgentContext = {
  /** the person: "owner" or `u_…` */
  sub: string;
  /** their username (the folder name under /users) */
  usr?: string;
  /** the person's roles in your app (your manifest's slugs) */
  scopes: string[];
  /** what the person gave the agent in your app; "read" never changes anything */
  access: "read" | "write";
  agent: AgentActor;
  claims: OwnWingClaims;
  /** the verified token, for `reportAudit` */
  token: string;
};

export type VerifyAgentOptions = {
  /** OwnWing ID's public key (`OWNWING_ID_PUBLIC_KEY`) */
  publicKey: string | import("node:crypto").KeyObject;
  /** OwnWing ID's address (`OWNWING_ID_ISSUER`) */
  issuer: string;
  /** your manifest's `id` */
  audience: string;
  now?: number;
};

export type AgentTokenResult = { ok: true; context: AgentContext } | { ok: false; reason: string };

/** Never records a token id: the gateway keeps one exchanged token for up to 90 seconds and calls with it again and again. */
const reusable: Spent = { claim: () => true };

/**
 * The token the gateway sends your MCP server (`Authorization: Bearer …`): an OwnWing token for your
 * app by token exchange, at most 120 seconds, `amr ["device"]`, plus `act` (the agent) and `access`
 * (`read` or `write`). Checked as the phone's token is (signature, issuer, audience, lifetime), except
 * that it may be shown many times, and a token without `act` or `access` is refused: a person's own
 * token never opens your MCP server.
 */
export function verifyAgentToken(token: string, opts: VerifyAgentOptions): AgentTokenResult {
  const r = verifyTokenSteps(token, { ...opts, nonce: null, replay: reusable }, true);
  if (!r.ok) return r;
  const c = r.claims;
  const act = (c as { act?: { sub?: unknown; name?: unknown } }).act;
  const access = (c as { access?: unknown }).access;
  if (!act || typeof act.sub !== "string" || !/^agent:ag_[A-Za-z0-9_-]+$/.test(act.sub)) return { ok: false, reason: "not a coding agent's token" };
  if (access !== "read" && access !== "write") return { ok: false, reason: "no access level" };
  const agent: AgentActor = { id: act.sub.slice("agent:".length), ...(typeof act.name === "string" ? { name: act.name } : {}) };
  return { ok: true, context: { sub: c.sub, ...(c.usr ? { usr: c.usr } : {}), scopes: scopesOf(c), access, agent, claims: c, token } };
}

/** The token of an `Authorization: Bearer <token>` header, or null. */
export const bearerToken = (header: string | null | undefined): string | null => /^Bearer ([A-Za-z0-9._-]+)$/i.exec(header ?? "")?.[1] ?? null;

// ───────────── tools

/** The stable codes an agent reads in `structuredContent.error.code` (apps/mcp/AGENTS.md), plus `forbidden`. */
export type ToolErrorCode = "not_found" | "invalid_arguments" | "forbidden" | "too_large" | "app_error";

/** Throw it from a tool for an error the agent should read; anything else becomes `app_error` without its message. */
export class ToolError extends Error {
  constructor(
    readonly code: ToolErrorCode,
    message: string,
  ) {
    super(message);
  }
}

const errorResult = (code: string, message: string) => ({
  isError: true as const,
  content: [{ type: "text" as const, text: message }],
  structuredContent: { error: { code, message } },
});

/** An id as the agent says it: the tool's name, with no app prefix (the gateway adds `<app>_`). */
const TOOL_NAME = /^[a-z][a-z0-9_]{1,39}$/;

export type OwnWingToolDef<In extends Record<string, unknown>, Out extends Record<string, unknown>> = {
  /** plain, snake_case: `search`, `add` (the gateway shows `<app>_<name>`) */
  name: string;
  title: string;
  /** written for an agent: what it does, what it returns, when to use it */
  description: string;
  /** "read" never changes anything; "write" needs the agent to have been given write */
  access: "read" | "write";
  /** write tools: removes or overwrites something (the `destructiveHint`) */
  destructive?: boolean;
  /** write tools: the same call twice leaves the same state (the `idempotentHint`) */
  idempotent?: boolean;
  /** a role of your manifest the person must hold (`hasScope`), e.g. "edit" */
  role?: string;
  /** zod shapes, as `McpServer.registerTool` takes them: `{ query: z.string() }` */
  inputSchema: Record<string, unknown>;
  outputSchema: Record<string, unknown>;
  /** the ids it touches, for the audit log (`ownwing://pomodoro/task/<id>`) */
  targets?: (args: In, result: Out) => string[];
  run: (args: In, ctx: AgentContext) => Promise<Out> | Out;
};

/** `extra.authInfo` of a request that `createMcpHandler` let in. */
export function contextOf(extra: { authInfo?: AuthInfo }): AgentContext {
  const c = extra.authInfo?.extra?.ownwing;
  if (!c) throw new ToolError("forbidden", "Not signed in.");
  return c as AgentContext;
}

/** Called after a tool ran, for the audit log: `reportAudit` bound to OwnWing ID's address. */
export type AuditSink = (ctx: AgentContext, entry: { tool: string; targets: string[]; result: "ok" | "error" }) => void;

/**
 * Registers a tool with OwnWing's naming and annotations: `readOnlyHint` for a read tool;
 * `destructiveHint` and `idempotentHint` for a write tool as declared; never `openWorldHint`.
 * A write tool for an agent that was only given read, or a role the person lacks, is a `forbidden`
 * tool error; a thrown `ToolError` is its code; anything else is `app_error`.
 */
export function ownwingTool<In extends Record<string, unknown>, Out extends Record<string, unknown>>(server: McpServer, def: OwnWingToolDef<In, Out>, audit?: AuditSink) {
  if (!TOOL_NAME.test(def.name)) throw new Error(`tool name ${JSON.stringify(def.name)}: plain snake_case, 2-40 characters, no app prefix`);
  const write = def.access === "write";
  if (!write && (def.destructive || def.idempotent)) throw new Error(`tool ${def.name}: a read tool is neither destructive nor idempotent-by-hint`);
  return server.registerTool(
    def.name,
    {
      title: def.title,
      description: def.description,
      inputSchema: def.inputSchema as never,
      outputSchema: def.outputSchema as never,
      annotations: write
        ? { title: def.title, readOnlyHint: false, destructiveHint: !!def.destructive, idempotentHint: !!def.idempotent, openWorldHint: false }
        : { title: def.title, readOnlyHint: true, openWorldHint: false },
    },
    (async (args: In, extra: { authInfo?: AuthInfo }) => {
      let ctx: AgentContext;
      try {
        ctx = contextOf(extra);
      } catch (e) {
        return errorResult((e as ToolError).code, (e as Error).message);
      }
      const done = (result: "ok" | "error", targets: string[] = []) => audit?.(ctx, { tool: def.name, targets, result });
      if (write && ctx.access !== "write") {
        done("error");
        return errorResult("forbidden", "This agent was given read access to this app only.");
      }
      if (def.role && !ctx.scopes.includes(def.role)) {
        done("error");
        return errorResult("forbidden", `The person doesn't have the "${def.role}" role in this app.`);
      }
      try {
        const out = await def.run(args, ctx);
        done("ok", def.targets?.(args, out) ?? []);
        return { content: [{ type: "text" as const, text: JSON.stringify(out) }], structuredContent: out };
      } catch (e) {
        done("error");
        if (e instanceof ToolError) return errorResult(e.code, e.message);
        return errorResult("app_error", "The app could not do that.");
      }
    }) as never,
  );
}

/** `ownwing://<app>/<kind>/<id>` */
export const resourceUri = (app: string, kind: string, id: string) => `ownwing://${app}/${kind}/${encodeURIComponent(id)}`;

/** The kind and id of one of your resource addresses, or null. */
export function parseResourceUri(uri: string, app: string): { kind: string; id: string } | null {
  const m = new RegExp(`^ownwing://${app.replace(/[^a-z0-9-]/g, "")}/([a-z][a-z0-9_-]*)/([^/?#]+)$`).exec(uri);
  if (!m) return null;
  try {
    return { kind: m[1]!, id: decodeURIComponent(m[2]!) };
  } catch {
    return null;
  }
}

/**
 * Tells OwnWing ID what the agent did (`POST <issuer-internal>/internal/mcp/audit`, Bearer the token
 * you were called with). Best effort: never throws, never delays the answer for more than 2 seconds.
 */
export async function reportAudit(auditUrl: string, ctx: AgentContext, app: string, entry: { tool: string; targets: string[]; result: "ok" | "error" }, fetcher: typeof fetch = fetch): Promise<void> {
  try {
    await fetcher(auditUrl, {
      method: "POST",
      headers: { authorization: `Bearer ${ctx.token}`, "content-type": "application/json" },
      body: JSON.stringify({ sub: ctx.sub, agent: `agent:${ctx.agent.id}`, app, ...entry }),
      signal: AbortSignal.timeout(2000),
    });
  } catch {
    /* the audit is best effort here; the gateway keeps its own entry */
  }
}

// ───────────── subscriptions

type Watcher = { sub: string; usr?: string; session: string; server: McpServer };

/**
 * `resources/subscribe`, kept per person: an agent hears of a change to a resource only if it is
 * theirs. Feed it from your own events: `publish(uri, owner)` when something changes (`owner` the
 * person it belongs to, or null for what everyone shares), `revoked(sub)` on OwnWing ID's `revoke`
 * event (`eventAction`), `gone(uri)` when it is deleted.
 */
export class Subscriptions {
  private watchers = new Map<string, Set<Watcher>>();

  /** Makes `server` (one session) answer `resources/subscribe` and `unsubscribe`; `canSee(ctx, uri)` says whether the person may. */
  attach(server: McpServer, sessionId: () => string, canSee: (ctx: AgentContext, uri: string) => boolean | Promise<boolean>) {
    // the low-level server: McpServer doesn't route subscriptions itself
    const low = server.server as unknown as {
      registerCapabilities(c: object): void;
      setRequestHandler(schema: unknown, h: (req: { params: { uri: string } }, extra: { authInfo?: AuthInfo }) => unknown): void;
    };
    low.registerCapabilities({ resources: { subscribe: true, listChanged: true } });
    low.setRequestHandler(SubscribeRequestSchema, async (req, extra) => {
      const ctx = contextOf(extra);
      if (!(await canSee(ctx, req.params.uri))) throw new ToolError("not_found", "No such resource.");
      let set = this.watchers.get(req.params.uri);
      if (!set) this.watchers.set(req.params.uri, (set = new Set()));
      const session = sessionId();
      if (![...set].some((w) => w.session === session)) set.add({ sub: ctx.sub, ...(ctx.usr ? { usr: ctx.usr } : {}), session, server });
      return {};
    });
    low.setRequestHandler(UnsubscribeRequestSchema, async (req) => {
      const set = this.watchers.get(req.params.uri);
      for (const w of set ?? []) if (w.session === sessionId()) set!.delete(w);
      if (set && !set.size) this.watchers.delete(req.params.uri);
      return {};
    });
  }

  /**
   * Tells every session of `owner` watching `uri` that it changed: the person's `sub`, or `{ usr }` when
   * you know them by username (as a storage folder does); null for what everyone shares.
   */
  async publish(uri: string, owner: string | { usr: string } | null = null): Promise<number> {
    let n = 0;
    for (const w of [...(this.watchers.get(uri) ?? [])]) {
      if (owner !== null && (typeof owner === "string" ? w.sub !== owner : w.usr !== owner.usr)) continue;
      try {
        await w.server.server.sendResourceUpdated({ uri });
        n++;
      } catch {
        this.drop(w.session);
      }
    }
    return n;
  }

  /** The resource is gone: nobody watches it any more. */
  gone(uri: string) {
    this.watchers.delete(uri);
  }

  /** Every watch of this person ends (OwnWing ID's `revoke` event). */
  revoked(sub: string) {
    for (const [uri, set] of this.watchers) {
      for (const w of set) if (w.sub === sub) set.delete(w);
      if (!set.size) this.watchers.delete(uri);
    }
  }

  /** A session ended. */
  drop(session: string) {
    for (const [uri, set] of this.watchers) {
      for (const w of set) if (w.session === session) set.delete(w);
      if (!set.size) this.watchers.delete(uri);
    }
  }

  get size() {
    let n = 0;
    for (const s of this.watchers.values()) n += s.size;
    return n;
  }
}

// ───────────── the HTTP endpoint

export type McpHandlerOptions = VerifyAgentOptions & {
  /** a new server per session, with its tools and resources registered (`ownwingTool`) */
  create: (ctx: AgentContext) => McpServer;
  /** subscriptions, when your server has resources agents can watch */
  subscriptions?: Subscriptions;
  /** whether a person may watch this resource (default: any that `parseResourceUri` of yours accepts is the caller's job) */
  canSee?: (ctx: AgentContext, uri: string) => boolean | Promise<boolean>;
  /** a session idle this long ends (default 30 minutes) */
  idleSeconds?: number;
};

type Session = { transport: { handleRequest(req: Request, o?: { authInfo?: AuthInfo }): Promise<Response>; close(): Promise<void> }; server: McpServer; sub: string; last: number };

/**
 * The Streamable HTTP endpoint (the gateway keeps a session per agent and app): `app.all("/mcp", (c) => handle(c.req.raw))`.
 * Answers 401 with a challenge to a missing or wrong token (nothing but the gateway's exchanged
 * tokens opens it), 404 to a session that isn't this person's. Returns `{ handle, close }`.
 */
export function createMcpHandler(opts: McpHandlerOptions) {
  const sessions = new Map<string, Session>();
  const idle = (opts.idleSeconds ?? 1800) * 1000;
  const sweep = setInterval(() => {
    for (const [id, s] of sessions) if (Date.now() - s.last > idle) void end(id);
  }, 60_000);
  sweep.unref();

  const end = async (id: string) => {
    const s = sessions.get(id);
    sessions.delete(id);
    opts.subscriptions?.drop(id);
    await s?.transport.close().catch(() => undefined);
  };
  const json = (status: number, body: unknown, headers: Record<string, string> = {}) => new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...headers } });

  async function handle(req: Request): Promise<Response> {
    const token = bearerToken(req.headers.get("authorization"));
    const v = token ? verifyAgentToken(token, opts) : ({ ok: false, reason: "no token" } as const);
    if (!v.ok) return json(401, { error: "invalid_token", error_description: v.reason }, { "www-authenticate": 'Bearer error="invalid_token"' });
    const ctx = v.context;
    const authInfo: AuthInfo = { token: ctx.token, clientId: ctx.agent.id, scopes: ctx.scopes, expiresAt: ctx.claims.exp, extra: { ownwing: ctx } };

    const id = req.headers.get("mcp-session-id");
    if (id) {
      const s = sessions.get(id);
      if (!s || s.sub !== ctx.sub) return json(404, { error: "no such session" });
      s.last = Date.now();
      return s.transport.handleRequest(req, { authInfo });
    }
    if (req.method !== "POST") return json(400, { error: "no session" });

    let session = "";
    const server = opts.create(ctx);
    const transport = new WebStandardStreamableHTTPServerTransport({
      sessionIdGenerator: () => (session = crypto.randomUUID()),
      onsessioninitialized: (sid) => {
        sessions.set(sid, { transport, server, sub: ctx.sub, last: Date.now() });
      },
      onsessionclosed: (sid) => {
        void end(sid);
      },
    });
    // the session id exists once the first request is answered: subscriptions read it when they are asked for
    opts.subscriptions?.attach(server, () => session, opts.canSee ?? (() => true));
    transport.onclose = () => {
      if (session) void end(session);
    };
    await server.connect(transport as never);
    return transport.handleRequest(req, { authInfo });
  }

  return {
    handle,
    sessions: () => sessions.size,
    async close() {
      clearInterval(sweep);
      for (const id of [...sessions.keys()]) await end(id);
    },
  };
}
