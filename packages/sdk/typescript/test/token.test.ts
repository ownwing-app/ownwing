import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ReplayCache, eventAction, hasScope, ownwingTheme, isFreshStepUp, scopesOf, verifyOwnWingEvent, verifyOwnWingToken } from "../src/index.js";

type Case = { name: string; token: string; audience: string; nonce?: string | null; now: number; valid: boolean };
const vectors = JSON.parse(readFileSync(new URL("../../../contracts/auth/vectors.json", import.meta.url), "utf8")) as {
  issuer: string;
  publicKey: string;
  cases: Case[];
  events: Case[];
};

const check = (c: Case, replay = new ReplayCache()) =>
  verifyOwnWingToken(c.token, { publicKey: vectors.publicKey, issuer: vectors.issuer, audience: c.audience, nonce: c.nonce ?? null, now: c.now, replay });
const checkEvent = (e: Case, replay = new ReplayCache()) =>
  verifyOwnWingEvent(e.token, { publicKey: vectors.publicKey, issuer: vectors.issuer, audience: e.audience, now: e.now, replay });

describe("packages/contracts/auth/vectors.json: sign-in tokens", () => {
  it.each(vectors.cases.map((c) => [c.name, c] as const))("%s", (_, c) => {
    const r = check(c);
    expect(r.ok, r.ok ? "accepted" : r.reason).toBe(c.valid);
  });
});

describe("packages/contracts/auth/vectors.json: events", () => {
  it.each(vectors.events.map((c) => [c.name, c] as const))("%s", (_, e) => {
    const r = checkEvent(e);
    expect(r.ok, r.ok ? "accepted" : r.reason).toBe(e.valid);
  });
});

describe("what a verified token says", () => {
  const find = (name: string) => vectors.cases.find((c) => c.name === name)!;

  it("is single use", () => {
    const replay = new ReplayCache();
    expect(check(find("web token, right nonce"), replay).ok).toBe(true);
    expect(check(find("web token, right nonce"), replay)).toEqual({ ok: false, reason: "token already used" });
  });

  it("carries roles as scope words, and a theme", () => {
    const r = check(find("member with a theme"));
    if (!r.ok) throw new Error(r.reason);
    expect(scopesOf(r.claims).length).toBeGreaterThan(0);
    expect(hasScope(r.claims, "library")).toBe(true);
    expect(hasScope(r.claims, "purge")).toBe(false);
    expect(ownwingTheme(r.claims.theme)).toBe("dark");
    expect(ownwingTheme("sepia")).toBeNull();
  });

  it("knows a fresh step-up", () => {
    const r = check(find("step-up token (acr, fresh auth_time)"));
    if (!r.ok) throw new Error(r.reason);
    expect(isFreshStepUp(r.claims, find("step-up token (acr, fresh auth_time)").now)).toBe(true);
    expect(isFreshStepUp(r.claims, r.claims.auth_time + 61)).toBe(false);
    expect(isFreshStepUp({ acr: undefined, auth_time: 1 }, 1)).toBe(false);
    expect(isFreshStepUp({ acr: "passcode", auth_time: 1 }, 1, true)).toBe(false);
  });

  it("acts on revoke and prefs, ignores the rest", () => {
    const ev = (name: string) => {
      const r = checkEvent(vectors.events.find((e) => e.name === name)!);
      if (!r.ok) throw new Error(r.reason);
      return r.event;
    };
    expect(eventAction(ev("revoke"))).toEqual({ kind: "revoke", sub: "u_abcdefgh23" });
    expect(eventAction(ev("prefs (light or dark)"))).toEqual({ kind: "prefs", sub: "u_abcdefgh23", theme: "dark" });
    expect(eventAction({ evt: "prefs", sub: "owner", theme: "sepia" })).toEqual({ kind: "ignore" });
    // the language rides along: a tag, "" for automatic (null), nothing from an older OwnWing ID
    expect(eventAction({ evt: "prefs", sub: "owner", theme: "dark", locale: "zh-Hans-CN" })).toEqual({ kind: "prefs", sub: "owner", theme: "dark", locale: "zh-Hans-CN" });
    expect(eventAction({ evt: "prefs", sub: "owner", theme: "dark", locale: "" })).toEqual({ kind: "prefs", sub: "owner", theme: "dark", locale: null });
    expect(eventAction({ evt: "prefs", sub: "owner", theme: "dark", locale: "<script>" })).toEqual({ kind: "prefs", sub: "owner", theme: "dark", locale: null });
    expect(eventAction({ evt: "hello", sub: "owner" })).toEqual({ kind: "ignore" });
    expect(eventAction({ evt: "logout", sub: "owner", sid: "b_1" })).toEqual({ kind: "logout", sub: "owner", sid: "b_1" });
  });
});
