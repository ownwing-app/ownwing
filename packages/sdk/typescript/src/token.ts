import { createPublicKey, timingSafeEqual, verify, type KeyObject } from "node:crypto";

/**
 * Home tokens (packages/contracts/auth/README.md § OwnWing token, § Verifying): a compact JWS signed with
 * Ed25519 by OwnWing ID. This file is the pure check: no environment, no clock unless you leave
 * `now` out, no network. Extracted from the first TypeScript app's token check.
 */

export type OwnWingClaims = {
  iss: string;
  /** "owner", or `u_` + ten base32 characters */
  sub: string;
  /** your client id */
  aud: string;
  iat: number;
  exp: number;
  jti: string;
  /** when the person last proved who they are at OwnWing ID */
  auth_time: number;
  amr: string[];
  /** the web's ID tokens carry the nonce of the sign-in; the phone's don't */
  nonce?: string;
  name?: string;
  /** the username: the folder name under /users */
  usr?: string;
  kind?: "admin" | "member" | "child" | "guest" | string;
  /** what they may do in your app: your manifest's role slugs, space-separated, never empty */
  scope: string;
  theme?: string;
  /** their language for every app, a BCP 47 tag (the OIDC `locale` claim); absent = automatic:
   * follow the browser's Accept-Language. `negotiate` in `@ownwing/sdk/i18n` picks the catalog. */
  locale?: string;
  sid?: string;
  /** step-up tokens only: "bio" (Face ID) or "passcode" */
  acr?: string;
};

export type OwnWingTheme = "system" | "light" | "dark";

/** A token's or event's `theme`, or null when it isn't one of the three (never a reason to refuse). */
export const ownwingTheme = (v: unknown): OwnWingTheme | null => (v === "system" || v === "light" || v === "dark" ? v : null);

/** A token's or event's `locale`: a BCP 47 tag, null for "automatic" ("" in a `prefs` event) or
 * anything malformed (never a reason to refuse), undefined when it isn't there at all. */
export const ownwingLocale = (v: unknown): string | null | undefined =>
  v === undefined ? undefined : typeof v === "string" && /^[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*$/.test(v) ? v : null;

/** The subjects an OwnWing token may name: the owner, or `u_` and ten base32 characters. */
export const validSub = (s: unknown): s is string => s === "owner" || (typeof s === "string" && /^u_[a-z2-7]{10}$/.test(s));

/** Spent token ids (step 4: a token is single use). Keep one per process, or bring your own. */
export interface Spent {
  /** true if `jti` was unused (and is now spent until `exp`); false on a replay. */
  claim(jti: string, exp: number, now: number): boolean;
}

/** Spent ids in memory, each kept until its token's `exp` (after that the token is refused anyway). */
export class ReplayCache implements Spent {
  private used = new Map<string, number>();

  claim(jti: string, exp: number, now: number): boolean {
    for (const [k, until] of this.used) if (until <= now) this.used.delete(k);
    if (this.used.has(jti)) return false;
    this.used.set(jti, exp);
    return true;
  }

  get size() {
    return this.used.size;
  }
}

export type VerifyOptions = {
  /** OwnWing ID's public key: a KeyObject, or the 32 raw bytes as base64url (`OWNWING_ID_PUBLIC_KEY`). */
  publicKey: KeyObject | string;
  /** OwnWing ID's address (`OWNWING_ID_ISSUER`), e.g. https://id.example.com */
  issuer: string;
  /** your client id: the manifest's `id` */
  audience: string;
  /** Web sign-in: the nonce this browser's sign-in carried. `null`: the phone's device token
   * (amr ["device"], no nonce). */
  nonce: string | null;
  /** seconds since the epoch; defaults to the clock */
  now?: number;
  /** where spent jtis are remembered: required, a token is single use */
  replay: Spent;
};

export type VerifyResult = { ok: true; claims: OwnWingClaims } | { ok: false; reason: string };

const B64URL = /^[A-Za-z0-9_-]*$/;
const MAX_LIFETIME = 300;
const SKEW = 60;

/** RFC 4648 §5 without padding, canonical only (re-encoding gives the same text). */
function b64url(part: string): Buffer | null {
  if (!B64URL.test(part) || part.length % 4 === 1) return null;
  const bytes = Buffer.from(part, "base64url");
  return bytes.toString("base64url") === part ? bytes : null;
}

function json(part: string): Record<string, unknown> | null {
  const bytes = b64url(part);
  if (!bytes) return null;
  try {
    const value: unknown = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
    return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

/** A KeyObject from the 32 raw public-key bytes (base64url). Throws if malformed. */
export function ownwingIdPublicKey(x: string): KeyObject {
  const raw = b64url(x.trim());
  if (!raw || raw.length !== 32) throw new Error("OWNWING_ID_PUBLIC_KEY must be the 32-byte Ed25519 public key, base64url without padding");
  return createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x: x.trim() }, format: "jwk" });
}

const isInt = (v: unknown): v is number => typeof v === "number" && Number.isSafeInteger(v);

/** Constant-time comparison of two strings. */
export const sameText = (a: string, b: string) => {
  const ab = Buffer.from(a);
  const bb = Buffer.from(b);
  return ab.length === bb.length && timingSafeEqual(ab, bb);
};

/** Steps 1–2: three parts, alg EdDSA, a strict Ed25519 signature. The payload, or why not. */
function signedPayload(token: string, publicKey: KeyObject | string): { ok: true; payload: Record<string, unknown> } | { ok: false; reason: string } {
  if (typeof token !== "string" || token.length > 4096) return { ok: false, reason: "malformed" };
  const parts = token.split(".");
  if (parts.length !== 3) return { ok: false, reason: "malformed" };
  const [h, p, s] = parts as [string, string, string];
  const header = json(h);
  if (!header) return { ok: false, reason: "malformed header" };
  if (header.alg !== "EdDSA") return { ok: false, reason: "alg must be EdDSA" };
  const signature = b64url(s);
  if (!signature || signature.length !== 64) return { ok: false, reason: "bad signature" };
  let key: KeyObject;
  try {
    key = typeof publicKey === "string" ? ownwingIdPublicKey(publicKey) : publicKey;
  } catch {
    return { ok: false, reason: "no usable OwnWing ID public key" };
  }
  if (key.asymmetricKeyType !== "ed25519") return { ok: false, reason: "no usable OwnWing ID public key" };
  let signed = false;
  try {
    signed = verify(null, Buffer.from(`${h}.${p}`, "ascii"), key, signature);
  } catch {
    signed = false;
  }
  if (!signed) return { ok: false, reason: "bad signature" };
  const payload = json(p);
  return payload ? { ok: true, payload } : { ok: false, reason: "malformed payload" };
}

/**
 * A sign-in token, web or phone: the spec's steps 1–5, in order. A coding agent's token (the MCP
 * gateway's exchange: `act`, `access`) passes those steps but signs no one in: it is refused here,
 * and only `verifyAgentToken` (`@ownwing/sdk/mcp`) takes it.
 */
export function verifyOwnWingToken(token: string, opts: VerifyOptions): VerifyResult {
  return verifyTokenSteps(token, opts, false);
}

/** Steps 1–5; `agent`: the token is a coding agent's (`verifyAgentToken`), else a sign-in that refuses one. @internal */
export function verifyTokenSteps(token: string, opts: VerifyOptions, agent: boolean): VerifyResult {
  const refuse = (reason: string): VerifyResult => ({ ok: false, reason });
  const signed = signedPayload(token, opts.publicKey);
  if (!signed.ok) return signed;
  const c = signed.payload;
  const now = opts.now ?? Math.floor(Date.now() / 1000);

  // 3. claims. An event (packages/contracts/auth § Events) never signs anyone in.
  if ("evt" in c) return refuse("an event, not a sign-in");
  if (c.iss !== opts.issuer) return refuse("wrong issuer");
  if (!validSub(c.sub)) return refuse("wrong subject");
  if (!("scope" in c)) return refuse("no scope");
  if (typeof c.scope !== "string" || !c.scope.split(" ").every((x) => /^[a-z]+$/.test(x))) return refuse("bad scope");
  if (typeof c.aud !== "string" || c.aud !== opts.audience) return refuse("wrong audience");
  if (!isInt(c.iat) || !isInt(c.exp)) return refuse("bad iat/exp");
  if (c.exp <= c.iat || c.exp - c.iat > MAX_LIFETIME) return refuse("lifetime too long");
  if (now < c.iat - SKEW) return refuse("issued in the future");
  if (now >= c.exp) return refuse("expired");
  if (typeof c.jti !== "string" || c.jti.length === 0 || c.jti.length > 128) return refuse("bad jti");
  if (!isInt(c.auth_time) || c.auth_time > c.iat) return refuse("bad auth_time");
  if (!Array.isArray(c.amr) || c.amr.length === 0 || !c.amr.every((m) => typeof m === "string")) return refuse("bad amr");
  if ("nonce" in c && typeof c.nonce !== "string") return refuse("bad nonce");

  // 4. single use (spent here even when step 5 then refuses the token, as the contract says)
  if (!opts.replay.claim(c.jti, c.exp, now)) return refuse("token already used");

  // an agent's token is for its MCP server alone: as a sign-in it would be a full session (read-only access included)
  if (!agent && "act" in c) return refuse("a coding agent's token can't sign anyone in");

  // 5. web: the nonce is this browser's, never a device token; phone: amr ["device"], no nonce
  if (opts.nonce === null) {
    if ("nonce" in c) return refuse("a device token takes no nonce");
    if (c.amr.length !== 1 || c.amr[0] !== "device") return refuse('a device token needs amr ["device"]');
  } else {
    if (c.amr.includes("device")) return refuse("a device token can't sign a browser in");
    if (typeof c.nonce !== "string" || !opts.nonce || !sameText(c.nonce, opts.nonce)) return refuse("wrong nonce");
  }
  return { ok: true, claims: c as OwnWingClaims };
}

/** The scope words of a verified token: your manifest's role slugs this person has. */
export const scopesOf = (claims: Pick<OwnWingClaims, "scope">): string[] => (typeof claims.scope === "string" ? claims.scope.split(" ").filter(Boolean) : []);

/** Whether a verified token gives `scope` (one of your role slugs, e.g. "edit"). */
export const hasScope = (claims: Pick<OwnWingClaims, "scope">, scope: string) => scopesOf(claims).includes(scope);

/** How long a step-up counts as "just now" (packages/contracts/auth § Step-up). */
export const STEP_UP_SECONDS = 60;

/**
 * Whether a verified token is a fresh step-up: `acr` "bio" (the phone's Face ID key) or
 * "passcode" (or only "bio" with `bioOnly`), and `auth_time` at most a minute ago. Device and
 * exchange tokens have no `acr`, so they never count. Also check `sub` is the person asking.
 */
export const isFreshStepUp = (c: Pick<OwnWingClaims, "acr" | "auth_time">, now: number, bioOnly = false) =>
  (c.acr === "bio" || (!bioOnly && c.acr === "passcode")) && now - c.auth_time <= STEP_UP_SECONDS && c.auth_time <= now + 30;

// ───────────── events (packages/contracts/auth § Events)

export type OwnWingEvent = { iss: string; sub: string; aud: string; iat: number; exp: number; jti: string; evt: string; theme?: string; locale?: string; sid?: string };

/** An OwnWing ID event: signature, issuer, audience, lifetime, single use. Act on it with `eventAction`. */
export function verifyOwnWingEvent(token: string, opts: Omit<VerifyOptions, "nonce">): { ok: true; event: OwnWingEvent } | { ok: false; reason: string } {
  const refuse = (reason: string) => ({ ok: false as const, reason });
  const signed = signedPayload(token, opts.publicKey);
  if (!signed.ok) return signed;
  const c = signed.payload;
  const now = opts.now ?? Math.floor(Date.now() / 1000);
  if (c.iss !== opts.issuer) return refuse("wrong issuer");
  if (!validSub(c.sub)) return refuse("wrong subject");
  if (c.aud !== opts.audience) return refuse("wrong audience");
  if (!isInt(c.iat) || !isInt(c.exp) || c.exp <= c.iat || c.exp - c.iat > MAX_LIFETIME || now < c.iat - SKEW || now >= c.exp) return refuse("expired");
  if (typeof c.evt !== "string" || typeof c.jti !== "string" || !c.jti) return refuse("not an event");
  if (!opts.replay.claim(c.jti, c.exp, now)) return refuse("event already used");
  return { ok: true, event: c as OwnWingEvent };
}

/** `prefs`: `locale` is a BCP 47 tag, null for automatic (the browser's language), undefined when
 * OwnWing ID didn't say (an older one): keep what the session has. */
export type EventAction = { kind: "revoke"; sub: string } | { kind: "prefs"; sub: string; theme: OwnWingTheme; locale?: string | null } | { kind: "logout"; sub: string; sid: string } | { kind: "ignore" };

/**
 * What a verified event asks: `revoke` (end every session of `sub`), `prefs` (their new light or
 * dark, and language), `logout` (end the one session `sid`). Anything else is ignored, never taken for a revoke.
 */
export function eventAction(e: Pick<OwnWingEvent, "evt" | "sub" | "theme" | "sid"> & { locale?: unknown }): EventAction {
  if (e.evt === "revoke") return { kind: "revoke", sub: e.sub };
  if (e.evt === "prefs") {
    const theme = ownwingTheme(e.theme);
    if (!theme) return { kind: "ignore" };
    const locale = ownwingLocale(e.locale);
    return locale === undefined ? { kind: "prefs", sub: e.sub, theme } : { kind: "prefs", sub: e.sub, theme, locale };
  }
  if (e.evt === "logout" && typeof e.sid === "string" && e.sid) return { kind: "logout", sub: e.sub, sid: e.sid };
  return { kind: "ignore" };
}
