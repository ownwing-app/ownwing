#!/usr/bin/env node
// Sign in to a dev/test Photos without a real OwnWing ID: mint an OwnWing token (packages/contracts/auth/README.md)
// with the DEV key and exchange it at POST /api/auth/phone, like the iPhone does. Node >= 22, no deps.
//
//   node scripts/dev-signin.mjs [base-url]            prints the cookie: photos_session=…
//   node scripts/dev-signin.mjs --mint [--nonce S] [--aud photos] [--amr passkey]   prints a token
//   node scripts/dev-signin.mjs --public-key          prints the dev public key (OWNWING_ID_PUBLIC_KEY)
//   … --sub u_abcdefgh23 --usr sara --scope "library shared"   someone else (behind the gateway)
//
// DEV/TEST ONLY. The key is the test seed of packages/contracts/auth/vectors.json (32 bytes of 0x07); its
// public half is published in that file, so anyone can mint with it. Only the test and review
// servers (scripts/test-server.sh, scripts/review-server.sh) trust it; production Photos is
// configured with OwnWing ID's real public key and refuses these tokens.
import crypto from "node:crypto";

const DEV_SEED = Buffer.alloc(32, 0x07);
const DEV_PUBLIC_KEY = "6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw"; // = public half of DEV_SEED

const b64 = (b) => Buffer.from(b).toString("base64url");

// Ed25519 private key from the 32-byte seed as a JWK (d = seed, x = its public key).
function devKey() {
  const der = Buffer.concat([Buffer.from("302e020100300506032b657004220420", "hex"), DEV_SEED]); // PKCS#8 wrapper, to derive x
  const x = crypto.createPublicKey(crypto.createPrivateKey({ key: der, format: "der", type: "pkcs8" })).export({ format: "jwk" }).x;
  return { key: crypto.createPrivateKey({ key: { kty: "OKP", crv: "Ed25519", d: b64(DEV_SEED), x }, format: "jwk" }), x };
}

function mint({ aud = "photos", nonce, amr, iss = "https://id.ownwing.localhost", lifetime = 60, sub = "owner", usr, scope } = {}) {
  const { key, x } = devKey();
  const now = Math.floor(Date.now() / 1000);
  const kid = b64(crypto.createHash("sha256").update(Buffer.from(x, "base64url")).digest().subarray(0, 8));
  const header = { alg: "EdDSA", typ: "JWT", kid };
  const payload = { iss, sub, aud, iat: now, exp: now + lifetime, jti: b64(crypto.randomBytes(16)), auth_time: now, amr: amr ? [amr] : [nonce ? "passkey" : "device"] };
  // someone other than the owner (multi-user, ADR 0006): their id, username and Photos scopes;
  // every token carries a scope, the owner's by default (what OwnWing ID gives them for Photos)
  if (usr) payload.usr = usr;
  payload.scope = scope ?? (aud === "photos" ? "library purge links shared" : undefined);
  if (!payload.scope) delete payload.scope;
  if (nonce) payload.nonce = nonce;
  const input = `${b64(JSON.stringify(header))}.${b64(JSON.stringify(payload))}`;
  return `${input}.${b64(crypto.sign(null, Buffer.from(input), key))}`;
}

async function main(argv) {
  const opt = (name) => {
    const i = argv.indexOf(name);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  if (argv.includes("--public-key")) {
    console.log(DEV_PUBLIC_KEY);
    return;
  }
  if (argv.includes("--mint")) {
    console.log(mint({ aud: opt("--aud"), nonce: opt("--nonce"), amr: opt("--amr"), sub: opt("--sub"), usr: opt("--usr"), scope: opt("--scope") }));
    return;
  }
  const base = (argv.find((a) => /^https?:\/\//.test(a)) ?? "http://127.0.0.1:8097").replace(/\/$/, "");
  const r = await fetch(`${base}/api/auth/phone`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ token: mint({ aud: "photos", sub: opt("--sub"), usr: opt("--usr"), scope: opt("--scope") }), deviceName: "dev-signin" }),
  });
  if (!r.ok) {
    console.error(`sign-in refused: ${r.status} ${await r.text()}`);
    process.exit(1);
  }
  const cookie = r.headers.getSetCookie().map((c) => c.split(";")[0]).find((c) => c.startsWith("photos_session="));
  if (!cookie) {
    console.error("no session cookie in the answer");
    process.exit(1);
  }
  console.log(cookie);
}

await main(process.argv.slice(2));
