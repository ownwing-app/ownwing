import { generateKeyPairSync, randomBytes, sign, type KeyObject } from "node:crypto";

/**
 * For your tests only: a throwaway OwnWing key and Home tokens signed with it, so you can test
 * your sign-in, roles and events without an OwnWing server running. Never use these keys for real.
 */
export type TestIssuer = {
  issuer: string;
  /** the public key as `OWNWING_ID_PUBLIC_KEY` takes it (32 bytes, base64url) */
  publicKey: string;
  privateKey: KeyObject;
  /** a signed token with these claims (`jti`, `iat`, `exp` filled in when absent) */
  sign(claims: Record<string, unknown>, now?: number): string;
};

export function testIssuer(issuer = "https://ownwing.ownwing.localhost"): TestIssuer {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const x = publicKey.export({ format: "jwk" }).x!;
  return {
    issuer,
    publicKey: x,
    privateKey,
    sign(claims, now = Math.floor(Date.now() / 1000)) {
      const header = { alg: "EdDSA", typ: "JWT", kid: "test" };
      const payload = { iss: issuer, iat: now, exp: now + 60, jti: randomBytes(16).toString("base64url"), ...claims };
      const b64 = (v: unknown) => Buffer.from(JSON.stringify(v)).toString("base64url");
      const signingInput = `${b64(header)}.${b64(payload)}`;
      return `${signingInput}.${sign(null, Buffer.from(signingInput, "ascii"), privateKey).toString("base64url")}`;
    },
  };
}

/**
 * A token as the OwnWing MCP gateway sends your MCP server (an exchange for `audience`): the
 * person's roles in `scope`, `access` `read` or `write`, and `act` naming the coding agent. 120 seconds.
 */
export function testAgentToken(
  t: TestIssuer,
  o: { audience: string; sub?: string; scope?: string; access?: "read" | "write"; agent?: string; now?: number; claims?: Record<string, unknown> },
): string {
  const now = o.now ?? Math.floor(Date.now() / 1000);
  return t.sign(
    {
      sub: o.sub ?? "owner",
      aud: o.audience,
      exp: now + 120,
      auth_time: now,
      amr: ["device"],
      scope: o.scope ?? "view edit",
      usr: "alice",
      access: o.access ?? "write",
      act: { sub: `agent:${o.agent ?? "ag_test"}`, name: "Claude Code" },
      ...o.claims,
    },
    now,
  );
}
