// Notifications: post into OwnWing's feed, and answer your own page's Notifications place
// (packages/contracts/notifications/README.md; docs/extensions.md § Notifications). Your server posts to
// OwnWing's service address (`http://id:3000`, the stack's network, never through the proxy) with no key:
// OwnWing knows you by the address your manifest's `service` host has, and keeps only the kinds your
// manifest's `notifications.kinds` declares. The Rust twin is `ownwing::notify` (keep them identical).
//
//   const n = notifier();
//   await n.notify(sub, (locale) => ({ kind: "round.done", title: tr(locale).t("…", "Focus done"), url: "/" }));
//   const relay = notificationsRoutes(n);   // after your sign-in check:
//   app.all("/api/notifications/*", async (c) => (await relay(c.req.raw, session.sub)) ?? c.notFound());

/** A link a notification offers besides its own (at most three). `url` is a path on your app's address. */
export interface NotificationAction {
  id: string;
  title: string;
  url: string;
}

/** What you post: a kind your manifest declares, a title (≤ 120) and body (≤ 500) in the person's language, a path to open. */
export interface Notification {
  kind: string;
  title: string;
  body?: string;
  /** a path on your app's address (`/a/42`); OwnWing makes it absolute */
  url?: string;
  actions?: NotificationAction[];
  /** a later post with the same key replaces this one (marked unread again): a state that repeats stays one row */
  key?: string;
}

/** A person, as OwnWing tells your app: the language to write in, and whether your app is on for them. */
export interface NotifyPerson {
  locale: string;
  on: boolean;
}

export interface NotifierOptions {
  /** OwnWing's service address (default `OWNWING_ID_INTERNAL_URL`, else `http://id:3000`) */
  ownwing?: string;
  /** tests: another fetch */
  fetch?: typeof fetch;
  /** how long a person's language and switch are kept (ms; default five minutes) */
  keep?: number;
  /** where a failed `notify` is told (default `console.warn`) */
  log?: (message: string) => void;
  /** tests: the time */
  now?: () => number;
}

export interface Notifier {
  /** OwnWing's address this posts to. */
  readonly ownwing: string;
  /** The person's language and switch for your app (kept a few minutes); null when OwnWing can't be asked. */
  person(sub: string): Promise<NotifyPerson | null>;
  /** Post `n` to `sub`: whether OwnWing kept it (false: they turned your app off, or don't use it). Throws `NotifyError` when OwnWing refuses it or can't be reached. */
  post(sub: string, n: Notification): Promise<boolean>;
  /** Write a notification in the person's language (`words` gets their language code) and post it, unless they turned your app off. Never throws: a problem is logged. Answers whether it was kept. */
  notify(sub: string, words: (locale: string) => Notification | Promise<Notification>): Promise<boolean>;
  /** OwnWing's answer to `GET|POST /internal/notifications[/read|/clear]` for `sub` and your app only (the relay's other half). */
  internal(sub: string, what: { list: { since?: number; before?: number; limit?: number } } | { read: string[] | undefined } | { clear: string[] | undefined }): Promise<Response>;
}

export class NotifyError extends Error {
  constructor(
    message: string,
    /** OwnWing's status (0: it didn't answer) */
    public status: number,
  ) {
    super(message);
    this.name = "NotifyError";
  }
}

export const NOTIFY_DEFAULT_URL = "http://id:3000";
const KEEP_MS = 5 * 60_000;
const TIMEOUT_MS = 5_000;

const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", "cache-control": "no-store" } });

export function notifier(opts: NotifierOptions = {}): Notifier {
  const env = typeof process === "undefined" ? undefined : process.env.OWNWING_ID_INTERNAL_URL?.trim();
  const base = (opts.ownwing?.trim() || env || NOTIFY_DEFAULT_URL).replace(/\/+$/, "");
  const f = opts.fetch ?? fetch;
  const keep = opts.keep ?? KEEP_MS;
  const now = opts.now ?? Date.now;
  const log = opts.log ?? ((m: string) => console.warn(m));
  const people = new Map<string, { p: NotifyPerson; at: number }>();
  const call = (path: string, init: RequestInit = {}) => f(`${base}${path}`, { ...init, signal: AbortSignal.timeout(TIMEOUT_MS) });
  const send = (path: string, body: unknown) => call(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

  const n: Notifier = {
    ownwing: base,
    async person(sub) {
      const k = people.get(sub);
      if (k && now() - k.at < keep) return k.p;
      try {
        const r = await call(`/internal/notifications/person?${new URLSearchParams({ sub })}`);
        if (!r.ok) return null;
        const v = (await r.json()) as Partial<NotifyPerson>;
        if (typeof v.locale !== "string" || typeof v.on !== "boolean") return null;
        const p = { locale: v.locale, on: v.on };
        people.set(sub, { p, at: now() });
        return p;
      } catch {
        return null;
      }
    },
    async post(sub, note) {
      let r: Response;
      try {
        r = await send("/internal/notifications", { ...clean(note), sub });
      } catch (e) {
        throw new NotifyError(`OwnWing didn't answer at ${base}: ${(e as Error).message}`, 0);
      }
      const v = (await r.json().catch(() => null)) as { kept?: unknown; error?: unknown } | null;
      if (!r.ok) throw new NotifyError(`OwnWing refused a notification (${r.status}): ${typeof v?.error === "string" ? v.error : ""}`, r.status);
      return v?.kept === true;
    },
    async notify(sub, words) {
      try {
        const p = (await n.person(sub)) ?? { locale: "en", on: true };
        if (!p.on) return false;
        return await n.post(sub, await words(p.locale));
      } catch (e) {
        log(`[notifications] ${(e as Error).message}`);
        return false;
      }
    },
    async internal(sub, what) {
      try {
        if ("list" in what) {
          const q = new URLSearchParams({ sub });
          const { since, before, limit } = what.list;
          if (since !== undefined) q.set("since", String(since));
          if (before !== undefined) q.set("before", String(before));
          if (limit !== undefined) q.set("limit", String(Math.min(100, Math.max(0, limit))));
          return relayed(await call(`/internal/notifications?${q}`));
        }
        const [path, ids] = "read" in what ? ["/internal/notifications/read", what.read] : ["/internal/notifications/clear", what.clear];
        return relayed(await send(path, ids ? { sub, ids } : { sub }));
      } catch (e) {
        log(`[notifications] OwnWing didn't answer at ${base}: ${(e as Error).message}`);
        return json(502, { error: "OwnWing didn't answer." });
      }
    },
  };
  return n;
}

/** OwnWing's answer, passed on as it is (its status and its JSON). */
async function relayed(r: Response): Promise<Response> {
  const v = await r.json().catch(() => null);
  return json(r.status, v);
}

/** The fields OwnWing takes, nothing else (no `app`: you post as yourself). */
function clean(n: Notification): Notification {
  const out: Notification = { kind: n.kind, title: n.title };
  if (n.body !== undefined) out.body = n.body;
  if (n.url !== undefined) out.url = n.url;
  if (n.actions?.length) out.actions = n.actions.map((a) => ({ id: a.id, title: a.title, url: a.url }));
  if (n.key !== undefined) out.key = n.key;
  return out;
}

const int = (v: string | null): number | undefined => (v !== null && /^\d{1,16}$/.test(v) ? Number(v) : undefined);

/**
 * Your page's own Notifications place, relayed to OwnWing for the signed-in person and your app only
 * (packages/contracts/notifications/README.md § An app's own Notifications place):
 *   GET  <path>?since=&before=&limit=   → {items, unread, apps, next}
 *   POST <path>/read   {ids?}           → {unread}
 *   POST <path>/clear  {ids?}           → {unread}
 * The answer to `req`, or null when it isn't one of these. Call it after your sign-in check (and your
 * check that a write came from your own page), with the person's `sub`. `path` default `/api/notifications`,
 * the one the web renderer reads.
 */
export function notificationsRoutes(n: Notifier, opts: { path?: string } = {}): (req: Request, sub: string) => Promise<Response | null> {
  const path = (opts.path ?? "/api/notifications").replace(/\/+$/, "");
  return async (req, sub) => {
    const url = new URL(req.url);
    if (req.method === "GET" && url.pathname === path) {
      const p = url.searchParams;
      return n.internal(sub, { list: { since: int(p.get("since")), before: int(p.get("before")), limit: int(p.get("limit")) } });
    }
    const which = req.method === "POST" && url.pathname === `${path}/read` ? "read" : req.method === "POST" && url.pathname === `${path}/clear` ? "clear" : null;
    if (!which) return null;
    const b = (await req.json().catch(() => ({}))) as { ids?: unknown } | null;
    const ids = Array.isArray(b?.ids) ? b.ids.filter((i): i is string => typeof i === "string").slice(0, 500) : undefined;
    if (Array.isArray(b?.ids) && ids?.length !== b.ids.length) return json(400, { error: "ids: a list of notification ids" });
    return n.internal(sub, which === "read" ? { read: ids } : { clear: ids });
  };
}
