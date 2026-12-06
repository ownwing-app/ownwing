import { createHash, randomBytes, type KeyObject } from "node:crypto";
import { ReplayCache, sameText, verifyOwnWingToken, type OwnWingClaims, type Spent } from "./token.js";

/**
 * The web sign-in (packages/contracts/auth/README.md § OpenID Connect, § A web app): authorization code +
 * PKCE, the code traded server to server, the ID token (an OwnWing token) verified with the nonce this
 * browser was given. Framework-free: `begin` and `finish` give you values; you set the cookie and
 * redirect with whatever server you use. Extracted from the first TypeScript app's sign-in and
 * Photos' (apps/photos/server/src/signin.rs).
 */

export type SignInConfig = {
  /** your client id at OwnWing ID: the manifest's `id` */
  clientId: string;
  /** `OWNWING_ID_ISSUER`: OwnWing ID's address, the tokens' `iss` */
  issuer: string;
  /** `OWNWING_ID_URL`: where browsers go (authorize, logout); usually the same as `issuer` */
  url: string;
  /** `OWNWING_ID_TOKEN_URL`: where your server trades a code, on the stack's network */
  tokenUrl: string;
  /** your callback, exactly as OwnWing ID registered it: `https://<your host>/auth/callback` */
  redirectUri: string;
  /** where OwnWing ID sends the browser after signing out: your registered post-logout address */
  postLogoutRedirectUri: string;
  /** `OWNWING_ID_PUBLIC_KEY`: the 32-byte Ed25519 key, base64url (missing = every sign-in refused) */
  publicKey: KeyObject | string | undefined;
  /** spent token ids; one in-memory cache per process by default */
  replay?: Spent;
  /** for tests: a fake token endpoint */
  fetch?: typeof fetch;
  /** for tests: seconds since the epoch */
  now?: () => number;
};

/** Reads the standard variables the stack sets (tools/agent/design/ownwing.md § The configuration contract). */
export function configFromEnv(env: Record<string, string | undefined>, app: { clientId: string; publicUrl: string; redirect?: string; postLogout?: string }): SignInConfig {
  const pick = (k: string, d: string) => env[k]?.trim() || d;
  const publicUrl = app.publicUrl.replace(/\/+$/, "");
  const issuer = pick("OWNWING_ID_ISSUER", "https://id.ownwing.localhost");
  return {
    clientId: app.clientId,
    issuer,
    url: pick("OWNWING_ID_URL", issuer).replace(/\/+$/, ""),
    tokenUrl: pick("OWNWING_ID_TOKEN_URL", "http://id:3000/oauth/token"),
    redirectUri: publicUrl + (app.redirect ?? "/auth/callback"),
    postLogoutRedirectUri: publicUrl + (app.postLogout ?? "/"),
    publicKey: env.OWNWING_ID_PUBLIC_KEY?.trim() || undefined,
  };
}

/**
 * The state cookie: set it on `begin`, read and clear it on `finish`. `Secure`, like your session
 * cookie: every OwnWing app is served over https. Only a plain-http development address (a preview
 * on 127.0.0.1) sets `secure: publicUrl.startsWith("https://")` instead, the same as its session cookie.
 */
export const STATE_COOKIE = { name: "ow_state", path: "/auth", maxAge: 600, httpOnly: true, secure: true, sameSite: "Lax" } as const;

/** A sign-in on its way, kept in the state cookie between `begin` and `finish`. */
export type Pending = { state: string; nonce: string; verifier: string; next: string };

/** Only same-site paths: "/" then not "/" or "\\"; no backslash, whitespace or control characters. */
export const safeNext = (next: unknown) => (typeof next === "string" && /^\/(?![\/\\])[^\\\s\u0000-\u001f\u007f]*$/.test(next) ? next : "/");

/** Random URL-safe text: `bytes` random bytes, base64url. */
export const randomToken = (bytes = 32) => randomBytes(bytes).toString("base64url");

/** The PKCE S256 challenge: base64url(SHA-256(verifier)), 43 characters. */
export const pkceChallenge = (verifier: string) => createHash("sha256").update(verifier, "ascii").digest("base64url");

const PART = /^[A-Za-z0-9_-]{16,256}$/;

/** `<state>.<nonce>.<verifier>.<base64url next>`: all base64url, so a dot never appears inside one. */
export const encodePending = (p: Pending) => [p.state, p.nonce, p.verifier, Buffer.from(p.next).toString("base64url")].join(".");

export function decodePending(cookie: string | undefined): Pending | null {
  const parts = (cookie ?? "").split(".");
  if (parts.length !== 4) return null;
  const [state, nonce, verifier, next] = parts as [string, string, string, string];
  if (!PART.test(state) || !PART.test(nonce) || !/^[A-Za-z0-9_-]{43,128}$/.test(verifier)) return null;
  return { state, nonce, verifier, next: safeNext(Buffer.from(next, "base64url").toString("utf8")) };
}

/** A fresh check OwnWing ID may be asked for: `prompt=login` (Face ID or the passcode again), `max_age`. */
export type Freshness = { prompt?: "none" | "login" | "consent"; maxAge?: number };

export type FinishResult =
  | { ok: true; claims: OwnWingClaims; next: string }
  /** `relogin`: OwnWing ID needs the person (a `prompt=none` that can't be silent): send them there */
  | { ok: false; status: 400 | 401 | 403 | 500 | 502; reason: string; relogin?: string };

/** What OwnWing ID answers a `prompt=none` with when the person has to do something. */
const INTERACTION = new Set(["login_required", "consent_required", "interaction_required", "account_selection_required"]);

export class SignIn {
  readonly config: SignInConfig;
  private replay: Spent;

  constructor(config: SignInConfig) {
    this.config = { ...config, url: config.url.replace(/\/+$/, "") };
    this.replay = config.replay ?? new ReplayCache();
  }

  /** Whether sign-in can work: the public key is set. Without it every sign-in fails closed (500). */
  get ready() {
    return !!this.config.publicKey;
  }

  /** GET /auth/login: a new state, nonce and PKCE verifier. Redirect to `url`; keep `cookie` in the state cookie. */
  begin(next: string, fresh: Freshness = {}): { url: string; cookie: string } {
    const p: Pending = { state: randomToken(24), nonce: randomToken(24), verifier: randomToken(48), next: safeNext(next) };
    return { url: this.authorizeUrl(p, fresh), cookie: encodePending(p) };
  }

  authorizeUrl(p: Pick<Pending, "state" | "nonce" | "verifier">, fresh: Freshness = {}) {
    const u = new URL(`${this.config.url}/oauth/authorize`);
    u.searchParams.set("response_type", "code");
    u.searchParams.set("client_id", this.config.clientId);
    u.searchParams.set("redirect_uri", this.config.redirectUri);
    u.searchParams.set("scope", "openid profile");
    u.searchParams.set("state", p.state);
    u.searchParams.set("nonce", p.nonce);
    u.searchParams.set("code_challenge", pkceChallenge(p.verifier));
    u.searchParams.set("code_challenge_method", "S256");
    if (fresh.prompt) u.searchParams.set("prompt", fresh.prompt);
    if (fresh.maxAge !== undefined) u.searchParams.set("max_age", String(fresh.maxAge));
    return u.toString();
  }

  /**
   * GET /auth/callback?code&state&iss: the state must be this browser's (the cookie) and the issuer
   * OwnWing ID; the code is traded with the verifier; the ID token must carry the nonce. Clear
   * the state cookie whatever the answer.
   */
  async finish(query: { code?: string | null; state?: string | null; iss?: string | null; error?: string | null }, cookie: string | undefined): Promise<FinishResult> {
    if (!this.ready) return { ok: false, status: 500, reason: "OwnWing ID isn't configured: set OWNWING_ID_PUBLIC_KEY" };
    const p = decodePending(cookie);
    if (!p || !query.state || !sameText(query.state, p.state)) return { ok: false, status: 400, reason: "this sign-in was not started here, or took too long; try again" };
    // RFC 9207: the answer names who sent it; only OwnWing ID's is taken
    if (query.iss !== this.config.issuer) return { ok: false, status: 400, reason: "this sign-in's answer did not come from OwnWing ID" };
    if (query.error) {
      if (INTERACTION.has(query.error)) return { ok: false, status: 401, reason: query.error, relogin: `/auth/login?next=${encodeURIComponent(p.next)}` };
      const code = query.error.replace(/[^A-Za-z0-9_]/g, "").slice(0, 64);
      return { ok: false, status: code === "access_denied" ? 403 : 400, reason: `OwnWing ID didn't sign you in (${code})` };
    }
    if (!query.code) return { ok: false, status: 400, reason: "the sign-in answer is missing its code" };
    const redeemed = await this.redeem(query.code, p.verifier);
    if (!redeemed.ok) return redeemed;
    const r = verifyOwnWingToken(redeemed.idToken, { publicKey: this.config.publicKey!, issuer: this.config.issuer, audience: this.config.clientId, nonce: p.nonce, now: this.config.now?.(), replay: this.replay });
    if (!r.ok) return { ok: false, status: 401, reason: `OwnWing ID sign-in refused: ${r.reason}` };
    return { ok: true, claims: r.claims, next: p.next };
  }

  /** Trades the code for the ID token, server to server: a public client, PKCE, no secret. */
  async redeem(code: string, verifier: string): Promise<{ ok: true; idToken: string } | { ok: false; status: 401 | 502; reason: string }> {
    const { tokenUrl, clientId, redirectUri } = this.config;
    const body = new URLSearchParams({ grant_type: "authorization_code", code, redirect_uri: redirectUri, code_verifier: verifier, client_id: clientId });
    let res: Response;
    try {
      res = await (this.config.fetch ?? fetch)(tokenUrl, {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded", Accept: "application/json" },
        body,
        redirect: "manual",
        signal: AbortSignal.timeout(10_000),
      });
    } catch (err) {
      return { ok: false, status: 502, reason: `OwnWing ID isn't answering (${tokenUrl}): ${err instanceof Error ? err.message : String(err)}` };
    }
    const answer = (await res.json().catch(() => null)) as { id_token?: unknown; error?: unknown; error_description?: unknown } | null;
    if (!answer) return { ok: false, status: 502, reason: `${tokenUrl} answered ${res.status} without JSON` };
    if (!res.ok) return { ok: false, status: 401, reason: `OwnWing ID refused the code: ${String(answer.error ?? res.status)} ${String(answer.error_description ?? "")}`.trim() };
    if (typeof answer.id_token !== "string") return { ok: false, status: 401, reason: "no id_token in OwnWing ID's answer" };
    return { ok: true, idToken: answer.id_token };
  }

  /** After ending your own session: sign this browser out of OwnWing ID too, then back to you. */
  logoutUrl() {
    const u = new URL(`${this.config.url}/oauth/logout`);
    u.searchParams.set("client_id", this.config.clientId);
    u.searchParams.set("post_logout_redirect_uri", this.config.postLogoutRedirectUri);
    return u.toString();
  }
}
