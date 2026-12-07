import { describe, expect, it } from "vitest";
import { STATE_COOKIE, SignIn, configFromEnv, decodePending, encodePending, pkceChallenge, safeNext } from "../src/index.js";
import { testIssuer } from "../src/testing.js";

const id = testIssuer("https://ownwing.example.com");

/** A fake OwnWing token endpoint: checks what a real one checks, answers an ID token. */
function fakeTokenEndpoint(claims: Record<string, unknown>, challenge: () => string) {
  const calls: URLSearchParams[] = [];
  const fetch = (async (_url: string, init: RequestInit) => {
    const form = new URLSearchParams(String(init.body));
    calls.push(form);
    const bad = (error: string) => new Response(JSON.stringify({ error }), { status: 400 });
    if (form.get("grant_type") !== "authorization_code" || form.get("client_id") !== "pomodoro") return bad("invalid_request");
    if (form.get("code") !== "hac_good") return bad("invalid_grant");
    if (form.get("redirect_uri") !== "https://pomodoro.example.com/auth/callback") return bad("invalid_grant");
    if (pkceChallenge(form.get("code_verifier") ?? "") !== challenge()) return bad("invalid_grant");
    return Response.json({ access_token: "hat_x", token_type: "Bearer", expires_in: 600, id_token: id.sign(claims) });
  }) as typeof globalThis.fetch;
  return { fetch, calls };
}

function setup(extra: Record<string, unknown> = {}) {
  let authorize = new URL("https://x");
  const person = { sub: "u_abcdefgh23", aud: "pomodoro", auth_time: Math.floor(Date.now() / 1000) - 5, amr: ["passkey"], usr: "sam", name: "Sam", scope: "view edit", ...extra };
  const config = configFromEnv({ OWNWING_ID_ISSUER: id.issuer, OWNWING_ID_PUBLIC_KEY: id.publicKey }, { clientId: "pomodoro", publicUrl: "https://pomodoro.example.com/" });
  const calls: URLSearchParams[] = [];
  const signIn = new SignIn({
    ...config,
    fetch: (async (url: string, init: RequestInit) => {
      // the ID token carries the nonce of the latest sign-in sent to OwnWing, as a real one would
      const endpoint = fakeTokenEndpoint({ ...person, nonce: authorize.searchParams.get("nonce") }, () => authorize.searchParams.get("code_challenge")!);
      const res = await endpoint.fetch(url, init);
      calls.push(...endpoint.calls);
      return res;
    }) as typeof fetch,
  });
  const begin = (next = "/x?y=1") => {
    const b = signIn.begin(next);
    authorize = new URL(b.url);
    return b;
  };
  return { signIn, begin, calls, authorize: () => authorize };
}

describe("the web sign-in", () => {
  it("keeps the state cookie as the session's: HttpOnly, Secure, Lax, on /auth only", () => {
    expect(STATE_COOKIE).toEqual({ name: "ow_state", path: "/auth", maxAge: 600, httpOnly: true, secure: true, sameSite: "Lax" });
  });

  it("reads the stack's variables", () => {
    const c = configFromEnv({ OWNWING_ID_ISSUER: "https://ownwing.example.com", OWNWING_ID_PUBLIC_KEY: " k " }, { clientId: "pomodoro", publicUrl: "https://pomodoro.example.com/" });
    expect(c).toMatchObject({ url: "https://ownwing.example.com", tokenUrl: "http://id:3000/oauth/token", redirectUri: "https://pomodoro.example.com/auth/callback", postLogoutRedirectUri: "https://pomodoro.example.com/", publicKey: "k" });
  });

  it("sends the browser to OwnWing with PKCE, state and nonce", () => {
    const { begin, authorize } = setup();
    const b = begin();
    const u = authorize();
    expect(u.origin + u.pathname).toBe("https://ownwing.example.com/oauth/authorize");
    expect(Object.fromEntries(u.searchParams)).toMatchObject({ response_type: "code", client_id: "pomodoro", redirect_uri: "https://pomodoro.example.com/auth/callback", scope: "openid profile", code_challenge_method: "S256" });
    const p = decodePending(b.cookie)!;
    expect(u.searchParams.get("state")).toBe(p.state);
    expect(u.searchParams.get("nonce")).toBe(p.nonce);
    expect(u.searchParams.get("code_challenge")).toBe(pkceChallenge(p.verifier));
    expect(p.next).toBe("/x?y=1");
  });

  it("trades the code and verifies the ID token", async () => {
    const { signIn, begin, authorize, calls } = setup();
    const b = begin();
    const r = await signIn.finish({ code: "hac_good", state: authorize().searchParams.get("state"), iss: id.issuer }, b.cookie);
    expect(r).toMatchObject({ ok: true, next: "/x?y=1", claims: { sub: "u_abcdefgh23", usr: "sam", scope: "view edit" } });
    expect(calls[0]!.get("code_verifier")).toBe(decodePending(b.cookie)!.verifier);
  });

  it("refuses a state that isn't this browser's, another issuer, a bad code", async () => {
    const { signIn, begin, authorize } = setup();
    const b = begin();
    const state = authorize().searchParams.get("state");
    expect(await signIn.finish({ code: "hac_good", state: "x".repeat(32), iss: id.issuer }, b.cookie)).toMatchObject({ ok: false, status: 400 });
    expect(await signIn.finish({ code: "hac_good", state, iss: id.issuer }, undefined)).toMatchObject({ ok: false, status: 400 });
    expect(await signIn.finish({ code: "hac_good", state, iss: "https://evil.example" }, b.cookie)).toMatchObject({ ok: false, status: 400 });
    expect(await signIn.finish({ code: "hac_bad", state, iss: id.issuer }, b.cookie)).toMatchObject({ ok: false, status: 401 });
    expect(await signIn.finish({ error: "access_denied", state, iss: id.issuer }, b.cookie)).toMatchObject({ ok: false, status: 403 });
    expect(await signIn.finish({ error: "login_required", state, iss: id.issuer }, b.cookie)).toMatchObject({ ok: false, relogin: "/auth/login?next=%2Fx%3Fy%3D1" });
  });

  it("refuses an ID token for another nonce (a sign-in started elsewhere)", async () => {
    const { signIn, begin, authorize } = setup();
    const first = begin();
    const state = authorize().searchParams.get("state")!;
    begin(); // the token endpoint now answers with the second sign-in's nonce
    const p = decodePending(first.cookie)!;
    const r = await signIn.finish({ code: "hac_good", state, iss: id.issuer }, encodePending({ ...p, state }));
    expect(r).toMatchObject({ ok: false, status: 401 });
  });

  it("fails closed without a public key", async () => {
    const s = new SignIn({ ...configFromEnv({}, { clientId: "pomodoro", publicUrl: "https://pomodoro.example.com" }) });
    expect(s.ready).toBe(false);
    expect(await s.finish({ code: "c", state: "s", iss: "i" }, undefined)).toMatchObject({ ok: false, status: 500 });
  });

  it("signs out of OwnWing too, and only returns to same-site paths", () => {
    const { signIn } = setup();
    expect(signIn.logoutUrl()).toBe("https://ownwing.example.com/oauth/logout?client_id=pomodoro&post_logout_redirect_uri=https%3A%2F%2Fpomodoro.example.com%2F");
    expect(["/a", "//evil.com", "/\\evil", "https://evil.com", "/a b"].map(safeNext)).toEqual(["/a", "/", "/", "/", "/"]);
    // RFC 7636 appendix B
    expect(pkceChallenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")).toBe("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
  });
});
