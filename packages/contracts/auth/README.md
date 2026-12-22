# OwnWing: one sign-in for every app, for every person

OwnWing lives at **https://id.&lt;domain&gt;** (`apps/auth`; the host is configured, below
`https://ownwing.example.com`). It is the only place anyone signs in: Face ID, Touch ID, Windows Hello or a fingerprint (a passkey bound
to that host) or a username and passcode, with a two-step code for people who turned one on. It is
an **OpenID Connect provider**: every web app (Photos, Files, Notes, Calendar, Reminders, Contacts), the MCP gateway and the extensions sign
people in with the authorization code flow and PKCE; the OwnWing iPhone app signs in with the
native flow and keeps a rotating refresh token. Apps never see a password: they verify **OwnWing
tokens** signed by OwnWing and keep sessions of their own. Design: `tools/agent/design/sso.md`,
`tools/agent/design/extensions.md`. Owner's decisions: one sign-in for web and iPhone, its own host, no
per-app passwords (2026-11-29); people with their own accounts (ADR 0006); authentik's architecture
(2026-11-30); OwnWing and the plain app names (2026-12-01).

**Wire names stay** from before the name: the "OwnWing token", `X-OwnWing-Step-Up`, `/api/auth/phone`,
`ownwing-id`, `OWNWING_ID_*`, `ownwing://auth/callback`, `ownwing-stepup:v1`, `/.ownwing-auth/` and the
`X-OwnWingLab-*` headers. **Client ids** default to the plain names (`photos`, `files`; an
extension's own id, such as `pomodoro`); an install made before them keeps `photos` and `files`
(`apps/auth/README.md` § Configuration). An app takes its own id from its configuration.

Treat every app host as its own *site*: no shared cookies (they may not even share a registrable
domain: `home.arpa`, for one, is on the Public Suffix List). Everything goes through redirects or
server to server.

The owner (`sub: "owner"`, forever) is an admin and gives each person apps, with a role per app,
directly or through groups. Tokens say who the person is and what they may do in that one app;
someone without an app never gets a token for it.

## OwnWing token

A compact JWS (JWT), Ed25519:

```
base64url(header) "." base64url(payload) "." base64url(signature over the first two parts)
header  = {"alg":"EdDSA","typ":"JWT","kid":"<kid>"}
payload = {
  "iss": "https://ownwing.example.com",      // the issuer: OwnWing's own address
  "sub": "owner" | "u_<10 base32>",   // the person; the owner is always "owner"
  "aud": "photos" | "files" | "<extension id>" | …,   // the client id
  "iat": 1795564800, "exp": 1795564860,   // seconds; lifetime ≤ 300
  "jti": "<16 random bytes, base64url>",  // single use
  "auth_time": 1795564790,            // when the person last proved who they are at OwnWing
  "amr": ["passkey"] | ["passcode"] | ["device"],
  "nonce": "<the app's nonce>",       // the web's ID tokens; absent on the phone's
  "name": "Sam", "usr": "sam",        // display name and username
  "kind": "admin" | "member" | "child" | "guest",
  "scope": "library purge links shared",   // what they may do in this app: space-separated, never empty
  "theme": "system" | "light" | "dark",    // their light or dark for every app (absent = system)
  "locale": "fr" | "zh-Hans-CN" | …,       // their language for every app, BCP 47 (absent = automatic)
  "sid": "b_<browser>" | "d_<device>",     // the OwnWing session it came from
  "acr": "bio" | "passcode",               // step-up tokens only (below)
  "act": {"sub": "agent:<client id>", "name": "Claude Code"},   // a coding agent's token only (§ Coding agents)
  "access": "read" | "write"               // with act: what the agent may do in this app
}
```

Scopes per app (roles are named bundles of them). The core apps' are in
`apps/auth/server/src/users.rs`; an extension's are its manifest's `auth.roles`, sent as the bare
words (`view edit`), and its built-in roles are its `auth.presets` (`sample-notes.household`):

| App (client id) | Scopes |
|---|---|
| Photos (`photos`) | `library` (their own library and phone backup), `purge`, `links`, `shared` |
| Files (`files`) | `files` (their own drive), `share`, `links`, `shared` |
| an extension, e.g. Sample Notes (`sample-notes`, the fictional one in these fixtures) | its manifest's `auth.roles`: `view`, `edit`, `share`, `archive`, `export`†, `purge`† |

† admin accounts only (an extension's `auth.adminOnly`). An extension gives a guest nothing. A child never gets `purge` or `links` (nor an extension's admin-only roles); a guest only `shared`. Roles
are `<client id>.<slug>` (`photos.library`).

base64url is RFC 4648 §5 **without padding**. JSON is compact (no spaces).

### Verifying (every app does exactly this)

1. Split into three parts; decode header; require `alg == "EdDSA"`.
2. Verify the Ed25519 signature of the ASCII bytes `part0 "." part1` with the OwnWing public
   key (32 raw bytes, base64url, from env `OWNWING_ID_PUBLIC_KEY`). Strict verification.
3. Decode payload: refuse it if it has `evt` (an event never signs anyone in); `iss` ==
   `OWNWING_ID_ISSUER` (OwnWing's address, `https://ownwing.<domain>`); `sub` is `"owner"` or matches
   `^u_[a-z2-7]{10}$`; `scope` is present, lowercase words separated by single spaces; `aud` ==
   this app's client id; `iat - 60 ≤ now < exp`; `exp - iat ≤ 300`.
4. `jti` not seen before (keep the used ones until their `exp`, across restarts).
5. Web (the ID token of the code flow): `nonce` present and equal to the one this browser's
   sign-in carried, and `amr` is not `["device"]`. Phone (`POST /api/auth/phone`): `amr ==
   ["device"]` and no `nonce`. (The jti is spent in step 4 even when step 5 then refuses the token.)

Then the app's own rule: the person's own partition, limited to their `scope`. An app session made
from a token counts as vouched for from the token's `iat`, so a token minted just before a revoke
starts nothing after it.

Test vectors: `vectors.json` (a fixed key pair; valid tokens and tokens that must be refused, each
with the reason; `events` are event-token cases; every case shares one jti, so give each a fresh
replay set; their issuer is the fixed `https://ownwing.example.com`, test data only). Every
implementation's tests run them; `cargo run --bin vectors` (in `apps/auth/server`) regenerates them.

## OpenID Connect

Discovery: `GET /.well-known/openid-configuration` (`openid-configuration.json`). Keys:
`GET /.well-known/jwks.json` (OKP/Ed25519, `kid` = the first 8 bytes of SHA-256 of the public key).

```
GET  /oauth/authorize?response_type=code&client_id=<app>&redirect_uri=<exactly registered>
       &scope=openid[ profile][ offline_access]&state=<8–256 URL-safe>&nonce=<opt>
       &code_challenge=<base64url(SHA-256(verifier)), 43 chars>&code_challenge_method=S256
       [&prompt=none|login|consent][&max_age=<s>]
  → 303 <redirect_uri>?code=hac_…&state&iss=https://ownwing.example.com       (code: 60 s, single use)
  → 303 <redirect_uri>?error=…&error_description&state&iss                 invalid_request (no PKCE, bad
        state), unsupported_response_type, invalid_scope (no openid), login_required / consent_required
        / access_denied (prompt=none)
  → 303 /signin?return=…   not signed in, or max_age passed; prompt=login always (then max_age=60)
  → 303 /denied?app&why    noaccess (not this person's app) or notready (owner only for now)
  → 303 /consent?client&return   the application asks first and they haven't agreed yet
  → 400 (a page, no redirect)    unknown app, or a redirect_uri that isn't exactly one of its own
POST /oauth/token   (application/x-www-form-urlencoded, or JSON)
  client: client_id (a public client, PKCE only), or HTTP Basic / client_secret for one with a secret
  grant_type=authorization_code  code, redirect_uri (the same), code_verifier
  grant_type=refresh_token        refresh_token (rotates: keep the new one; the old one works 30 s more)
  grant_type=urn:ietf:params:oauth:grant-type:token-exchange   (the native apps only)
      subject_token=<its access token>, subject_token_type=urn:ietf:params:oauth:token-type:access_token,
      audience=<module>  → access_token = that module's OwnWing token (amr ["device"], 300 s)
  → {access_token: "hat_…", token_type: "Bearer", expires_in, id_token, scope, refresh_token?: "hrt_…"}
  → 400 {error: invalid_grant | invalid_request | unsupported_grant_type | invalid_target | unauthorized_client,
         error_description}; 401 invalid_client; 403 access_denied (exchange: not their app)
GET|POST /oauth/userinfo   Bearer <access token> → {sub, name, preferred_username, usr, kind, theme, locale?}
POST /oauth/revoke          client + token (RFC 7009) → 200 {} always. The phone's refresh token = it signs out.
GET  /oauth/logout?client_id|id_token_hint&post_logout_redirect_uri=<exactly registered>&state
                            signs this browser out of OwnWing, then back (or /signin)
GET  /api/consent?client → {app:{id,name,detail}, scopes:[{id,label}], given}    POST /api/consent {client}
```

- The **ID token is an OwnWing token**: `aud` = client id, `nonce` = the request's, `amr`, `auth_time`,
  `scope` = the app's scopes, `sid`.
- A code shown twice is refused, and what it gave the first time (access and refresh tokens) ends.
- **Refresh tokens** (`hrt_<family>_<secret>`) rotate at every use. Showing a spent one that isn't the
  one just replaced (within 30 s) is **reuse**: the family ends, its session is signed out, every
  app gets `revoke` for the person, and the audit log says `token.reuse`.
- Codes and access tokens (`hat_…`, 10 minutes by default) live in memory: after a restart a client
  refreshes. Refresh families are in `data/grants.json` (hashes only).

### A web app

```
GET https://<app host>/<page>           no app session → 302 /auth/login?next=/<page>
GET /auth/login?next=…                  (app) a state, a nonce and a PKCE verifier in its state cookie
                                        (HttpOnly; Secure; SameSite=Lax; Path=/auth; 10 min), then
  → 302 https://ownwing.example.com/oauth/authorize?client_id=<app>&redirect_uri=https://<app host>/auth/callback&…
GET /auth/callback?code&state&iss       (app) state and iss checked against the cookie; the code traded
                                        server to server at /oauth/token with the verifier; the ID token
                                        verified (nonce = the cookie's); the app's own session started
  → 302 <next>                          only same-site paths ("/" + not "/" or "\\" next, no control characters)
```

- A fresh check (step-up on the web: an app's sensitive actions, an extension's gates):
  `prompt=login`, then the ID token's `auth_time`.
- Sign out: end the app's own session, then send the browser to `https://<id host>/oauth/logout?
  client_id=<app>&post_logout_redirect_uri=<its registered address>`: one Sign out ends OwnWing on
  this browser, like Google or Apple.
- API routes answer 401 JSON; the page sends the browser to `/auth/login?next=…`. Errors on
  `/auth/*`: 400 for a missing or mismatched state, 401 for a refused code or token, 500 when
  `OWNWING_ID_PUBLIC_KEY` is missing (fail closed).

## Sign-in flows

```
POST /api/flows/<authentication|native|stepup>  {…start}           → {ok, data:{id, flow, stage, …challenge}}
POST /api/flows/<…>                              {id, stage, …answer} → the next challenge, or stage "done"
  start authentication: {return?: "/path", device?}
  start native: {clientId: "ownwing-ios" | "ownwing-android", redirectUri: "ownwing://auth/callback",
                 codeChallenge, codeChallengeMethod: "S256", deviceName, deviceKind, stepUpKey?}
                 (deviceKind: iphone, ipad, mac or android)
  identification → {passkey: bool}        answer {stage:"identification", username}, or (web) {stage:"passkey"}
  passkey        → {options}              answer {stage:"passkey", response}
  passcode       → {username}             answer {stage:"passcode", passcode}
  totp           → {}                     answer {stage:"totp", code}
  done (web)     → {user, redirect, offerPasskey}   + the session cookie
  done (native)  → {user, code, redirectUri}        → POST /oauth/token (authorization_code + verifier)
  errors: 401 wrong answer (the flow stays at its stage; `mfa:"totp"` at the code stage), 410
          {restart:true} expired / too many wrong codes, 429 {retryAfter} the policies, 400 out of order
  starting one: 30 per address (an IPv6 one: its /64) per 10 minutes, then 429 {retryAfter}; at most
          1000 unfinished in all, the oldest dropped first
```

Samples: `flow.json` (the phone, with a two-step code), `token.json` (its tokens, a module's token by
exchange, refusals). A username is always required; an unknown one still gets the passcode stage and
the same "not right". A passkey sign-in asks for no code (it already is possession and biometrics).

## The iPhone (the OwnWing app)

- **Sign in, once per phone:** the `native` flow (username, passcode, the two-step code when asked;
  `stepUpKey`: the phone's Secure Enclave public key, registered with this passcode), then the code at
  `/oauth/token` with the PKCE verifier. The keychain keeps the refresh token behind Face ID; the
  access token lives in memory.
- **Finding the apps:** the phone knows only OwnWing's address; after signing in it reads
  `GET /api/apps` (§ The launcher) for every app it may open and its public address.
- **A module:** a five-minute OwnWing token by token exchange (`audience=<client id>`), traded at the
  module's `POST <its url>/api/auth/phone {token, deviceName?}` (under its own API prefix if it has one) for
  the module's own credential. A 401 from a module means: exchange again, retry once.
- **Refresh:** when the access token is gone or nearly so; one refresh at a time (two with the same
  token would look like a copy and end the session). `invalid_grant` = signed out at OwnWing.
- **Its own account**, `Authorization: Bearer <access token>`: `GET|POST /api/account` (the view in
  `account.json`; POST `{unlock?, faceSignIn?}` records how it opens and whether Face ID signs it in
  again), `GET|DELETE /api/devices`, `POST /api/account/verify {passcode}` (403 when wrong; nothing
  issued), `/api/prefs`, `/api/account/*`, `/api/admin/*` (with `X-OwnWing-Step-Up`, below).
- **Sign out:** `POST /oauth/revoke` with the refresh token; that ends the device session and every
  token it had.
- "Sign in with Face ID" keeps the passcode in the keychain behind Face ID (checked first with
  `/api/account/verify`), so signing in again is a Face ID glance.
- **The Android app** does all of the above as its own native client, `ownwing-android`
  (`deviceKind` "android"), with the same redirect address; its refresh token lives in the Android
  keystore. A code or token of one native client is refused for the other. Its step-up key comes later
  (`tools/agent/parity.md`).

## Step-up (a fresh check from the phone that a server can verify)

**The key.** The phone makes a P-256 key in its Secure Enclave with `.biometryCurrentSet` +
`.privateKeyUsage` (it signs only after Face ID, and dies when Face ID's enrolment changes) and
registers its public half **with the passcode**: `stepUpKey` (X9.63, base64url) in the native flow's
start, or `POST /api/account/device-key {publicKey, passcode, totp?}` (403 wrong passcode). `DELETE
/api/account/device-key` forgets it. Devices list `stepUp: true` when they have one.

**App Attest** (`OWNWING_ID_APP_ATTEST`, `apps/auth/server/src/attest.rs`): proof that the key was
made by the genuine OwnWing app on a real iPhone. `POST /api/account/device-key/challenge` → `{mode:
"off"|"optional"|"required", challenge?, expiresIn?}` (one-time, five minutes, for this device
session); the phone has `DCAppAttestService` attest a new key over `clientDataHash = SHA-256(challenge
(UTF-8) ‖ the step-up public key (X9.63))` and adds `attestation` (base64url) and `keyId` (base64) to
the enrolment; the answer says `attested`. OwnWing checks it as Apple documents (the chain to
Apple's App Attest root, the nonce, the key id, `rpIdHash` = SHA-256(`OWNWING_ID_APP_ID`), counter 0,
the production `aaguid`; the development one only when "optional") and keeps the key id with the
device. With "required" a key needs one, and until then step-up asks for the passcode; attesting the
key the native flow just registered needs no passcode again. "off" (dev builds, the simulator) asks
for nothing; a phone that can't attest sends none.

```
POST /api/flows/stepup  {audience: "photos" | "<extension id>" | … | "ownwing-id", method?: "passcode"}
     Authorization: Bearer <access token>                              (a browser: 400, sign in again)
  → {id, stage: "bio", challenge, message, audience}      the phone has a key: sign `message` (UTF-8)
  → {id, stage: "passcode", username}                     no key, or method "passcode" (→ "totp" if they have it)
POST /api/flows/stepup  {id, stage: "bio", signature}     ECDSA P-256 / SHA-256, DER, base64url
                                                          (CryptoKit `signature(for:).derRepresentation`)
POST /api/flows/stepup  {id, stage: "passcode", passcode} / {id, stage: "totp", code}
  → {id, flow: "stepup", stage: "done", token, expiresIn: 60, acr: "bio"|"passcode", audience}
  → 401 {restart:true} a wrong signature (the flow ends); 401 when another session answers; 429 the policies
message = "ownwing-stepup:v1\n" + challenge + "\n" + <device id> + "\n" + audience
```

**The token** (`stepup.json`): an OwnWing token for `audience` on the phone's path (`amr ["device"]`,
no `nonce`), 60 seconds, with `acr` and `auth_time` = the moment of the check. **What an app
requires for a sensitive action**, after the usual verification:

1. `acr` is `"bio"` or `"passcode"` (or only `"bio"` where Face ID itself is the point, such
   as an extension's gate on a remote shell);
2. `now - auth_time ≤ 60`;
3. `sub` is the person of the app session asking (and, if the app keeps it, `sid` is that session's).

A module token from a token exchange has no `acr`: it never counts as fresh. OwnWing's own changes
from the phone take `X-OwnWing-Step-Up: <token for "ownwing-id">` of the same session, within 120 s;
otherwise 403 `{reauth:true}`.

## Events

OwnWing tells the apps, server to server, at each application's `eventsUrl`:

```
POST <eventsUrl>/auth/events {token}    over the stack's Docker network
token payload = {"iss","sub","aud":"<app>","iat","exp","jti","evt", …}   same key, lifetime ≤ 300 s
  evt "revoke"                          drop every session of `sub` (they sign in again silently if they still may)
  evt "prefs", "theme", "locale"        their light or dark and language, for every session of theirs
                                        (locale: a BCP 47 tag, "" = automatic; absent from an older OwnWing)
  evt "logout", "sid"                   drop the one session `sid` (only apps marked sessionLogout get it)
  → 200 {ok:true}                       the app verified it (signature, iss, aud, lifetime, single-use jti)
```

`revoke` goes out when someone is paused, removed, reset with sign-out, their kind, apps, role or
groups change, an app shuts them out, or a copied refresh token is caught. OwnWing keeps
undelivered events in `data/outbox.json` and retries (10 s doubling to an hour) for 24 h; apps also
re-check with OwnWing at least every 24 h (web: a silent `/oauth/authorize`; phone: a new OwnWing
token), so a missed event is covered within a day. An event has no `auth_time`/`amr` and every
verifier refuses a payload with `evt` as a sign-in. An app ignores an `evt` it doesn't know.

## Light or dark, for every app

One setting for the whole suite, set in OwnWing (web: the account page; iPhone: Account › On this
iPhone). An app keeps the OwnWing token's `theme` with the person's session and serves it to its own
pages, and takes `prefs` events. `GET /api/prefs → {theme}`, `PUT /api/prefs {theme}` (a browser
session or the phone's bearer). Web apps paint first from their own `localStorage['ownwing-theme']`; the
iPhone's modules follow `ownwing.appearance` and set no colour scheme of their own.

## Languages, for every app

One language per person for the whole suite (2026-12-01), set in OwnWing (web: Settings › General ›
Language on each client: Automatic first, then the languages at least one app has, each by its own name
with the apps that have it). Kept as a BCP 47 tag from `tools/i18n/locales.json` (the languages OwnWing
knows: `fr`, `de-DE`, `zh-Hans-CN`, …); none = automatic. Decision 0024.

- Tokens carry it as the standard OIDC `locale` claim, **only when the person picked one**; so does
  `/oauth/userinfo`. Absent = automatic: a web app follows the browser's `Accept-Language`, a phone
  its own language.
- `GET /api/prefs → {theme, locale}`, `PUT /api/prefs {theme?, locale?}` (at least one; `locale`
  a tag from the list or `""` for automatic, anything else 400). `/api/me` and `/api/account` carry
  `locale` (null = automatic).
- Every change sends one `prefs` event with both `theme` and `locale` (`""` = automatic).
- An app picks among the languages it speaks (`negotiate` in `@ownwing/sdk/i18n`, `Messages::negotiate` in
  `ownwing::i18n`): the session's `locale` (from the claim or the last `prefs` event), or the one it falls
  back to (`de-DE` → `de`), else English, never a third language; no `locale`: the first of
  `Accept-Language` it speaks, else English. Chosen but not spoken: its pages carry the notice "Sample Notes
  isn't in French yet. Showing English." (`unspoken` says when). Its words
  come from its catalogs (the ownwing-i18n skill); dates and numbers from `Intl` / Foundation.
- What each app speaks besides English is `languages` on every app of `/api/apps`, `/api/me` and
  `/api/account`: BCP 47 tags, `[]` for English only, absent when OwnWing doesn't know (an application
  an admin registered). A core app's come from its catalogs (`apps/auth/server/src/languages.json`, written by
  `i18n build`), an extension's from its manifest's `languages`.

## Policies, two-step codes, sessions

- **Lockout:** 5 wrong passcodes or codes in a row for a username lock its passcode stage for 1 min,
  then 2, 4, 8, at most 15 per further miss (`data/lockout.json`, kept across restarts); a right answer
  clears it, a passkey still works. 10 tries per address (an IPv6 address counts as its /64) and
  100 *wrong* passcodes or codes for everyone per 10 minutes; right answers never count, and a
  passkey that verifies is never refused by either (a passkey that doesn't is a try for its
  address). Refused: 429 `{error, retryAfter}` + `Retry-After`. While a code is still owed, a right passcode
  doesn't clear the misses.
- **Two-step codes (TOTP, RFC 6238: SHA-1, 6 digits, 30 s, ±1 step, never the same step twice):**
  `GET /api/account/totp → {enabled}`; `POST /api/account/totp → {secret, uri}` (`otpauth://totp/OwnWing:<username>?…`);
  `POST /api/account/totp/confirm {code}`; `DELETE /api/account/totp` (fresh sign-in; not for a child).
  `/api/me`, the account view and the admin's person view say `mfa`. Sample: `totp.json`. Admin reset `{forgetTotp}`;
  `ownwing-id recover` turns them off. The secret is in `users.json` (mode 600), like the passcode hashes.
- **Sessions:** a browser (`b_<id>`: its OwnWing cookie names a record in `browsers.json`) or a
  device (`d_<id>`: the OwnWing app on a phone, iPad or Mac, in `devices.json`). Signing one out
  (account page, phone, admin, reuse) ends its refresh families and access tokens too.
- **Changes come from OwnWing's own pages** (cross-site request forgery; the cookie's
  `SameSite=Lax` doesn't stop a sibling subdomain, the same site). Every request but GET, HEAD and
  OPTIONS, except `/oauth/token`, `/oauth/revoke`, `/oauth/register`, `/oauth/introspect`,
  `/oauth/userinfo`, `/mcp` and `/internal/*` (they take no cookie): a browser's (it sends `Origin`
  or `Sec-Fetch-Site`) needs `Sec-Fetch-Site: same-origin`, or else an `Origin` exactly OwnWing's,
  else 403; with a body, `Content-Type: application/json`, else 415. A request with neither header
  (the phone, a script) passes unless it carries OwnWing's cookies without a
  bearer token (403). The cookie stays `Lax`: `Strict` would not stop a sibling either, and would
  drop the session when someone arrives from another site (a link in a mail, an agent opening the
  browser), so every app's sign-in would ask again.
- **Content-Security-Policy:** OwnWing's pages run only their own scripts and connect only to
  OwnWing (`api.rs` `CSP`); the server's own error pages allow nothing but their style and one
  line of script by its hash.

## Browsers, devices and passkeys (account page)

Every browser and device is listed and can be signed out on its own. Flow starts and
`/api/passkeys` may carry `device` (`iphone|ipad|mac|windows|android|linux|chromeos|other`), the
page's own idea of its device; otherwise the User-Agent decides (Safari on an iPad says Mac).

```
GET    /api/devices  → {ok, data:{devices:[{id, name, kind, createdAt, expiresAt, lastUsedAt, unlock,
                        faceSignIn, stepUp}], browsers:[{id, device, browser, amr, createdAt, expiresAt,
                        lastUsedAt}], current:<the asking browser's or device's id>}}
DELETE /api/devices {id}  → {ok, data:{signedOut}}   one of this person's; signedOut = it was the one asking
DELETE /api/devices {id:"others"} → {ok, data:{signedOut:false, count}}   every one but the asking one (not for children)
GET    /api/passkeys → {ok, data:{passkeys:[{id, name, synced, createdAt, lastUsedAt?, device,
                        usedOn:[{device, lastUsedAt}]}], canAdd}}
```

A passkey keeps the device it was made on and every device it has signed in on (an iCloud Keychain
passkey is one passkey on the iPhone, iPad and Mac). Sample of both lists, as the phone gets them:
`account.json`. Every list is the signed-in person's own.

## App passwords and the setup profile

For the sync clients OwnWing doesn't write (the iPhone's and the Mac's own Calendar, Reminders and
Contacts, Thunderbird, rclone, Windows Explorer): they send a username and a password, so OwnWing
issues the passwords and no app keeps one (`tools/agent/design/workspace.md` § 3.1, § 3.2;
`apps/auth/server/src/app_passwords.rs`). One per device, each app read or read-write; apps
`calendar`, `reminders`, `contacts`, `files`; 10 per person at most. The letters (four groups of four, `abcd-efgh-ijkm-npqr`:
lowercase and digits without `0 o 1 l`, any case, dashes or spaces optional) are shown once and kept
as a scrypt hash in `data/app-passwords.json` (mode 600). The OwnWing apps on phones and computers
never need one: they sign in with the native flow.

```
GET    /api/account/app-passwords → {passwords:[{id, name, apps:{<app>:"read"|"write"}, createdAt,
                                     lastUsedAt?, lastAddress?}], apps:[the ids they may choose], username}
POST   /api/account/app-passwords {name, apps:{<app>:"read"|"write"}} → {password, username, appPassword}
       fresh check (a recent sign-in; the phone: X-OwnWing-Step-Up), else 403 {reauth:true}
DELETE /api/account/app-passwords {id} → {count:1} | {id:"all"} → {count}
POST   /api/account/app-passwords/profile {name?, device?} → {url, expiresAt, appPassword}   fresh check
GET    <url>  → the profile, application/x-apple-aspen-config, once, for 5 minutes (no cookie: Safari opens it)
```

An app may be chosen when the person may reach it: if OwnWing registers the app (an application
with scopes), they need access to it there (`may_use`); an app it doesn't register yet is open to
every active person, limited by the password's own scope. Pausing, removing or "sign out
everywhere" (admin) revokes all of a person's app passwords. Sample: `app-passwords.json`.

**The setup profile** (`.mobileconfig`, unsigned): a fresh app password, read-write for whichever
of Calendar, Reminders and Contacts the person may reach, in one CalDAV account (Calendar and
Reminders are one server: the `calendar` app's public host) and one CardDAV account (the `contacts`
app's host), each `https`, the port of its origin. Hosts come from the applications registry, else
the configuration (`OWNWING_HOST_<APP>`, else `<app>.<domain>` on OwnWing's port). When the
stack uses Caddy's own CA, the profile also carries its root (`com.apple.security.root`) from
`OWNWING_ID_CA_FILE` (default `<data>/ca-root.crt`, kept by `./ownwing up` and `./ownwing ca`).
Its identifier is the install's (`<reversed id host>.ownwing.setup`), so installing it again on a
device replaces it.

### The apps' check (internal)

```
POST http://id:3000/internal/app-passwords/verify {username, password, app, address?}
  200 {sub, username, scopes:["<app>:read" | "<app>:write"], name}   name: the password's own (activity notes)
  401 {error:"invalid"}                         wrong, revoked, not for this app, paused, unknown username
  429 {error:"rate_limited", retryAfter} + Retry-After
```

Only for the apps that hold the key to OwnWing's internal routes: `X-OwnWing-Internal-Key: <the
key>` (`/run/service/id`, mounted into Files, Calendar and Contacts, never an extension:
`tools/agent/design/ownwing.md` § Trust inside the stack); without it, or with another, 403
`{error:"forbidden"}`. Caddy also answers `/internal/*` with 404.
`address` is the sync client's own address as the app saw it (an IP literal): it feeds the brakes
and the list's "last used from". **Brakes:** 10 failed checks per username (known or not) from one
address, and 20 per address, per 10 minutes (an IPv6 address counts as its /64), then 429 for that
username there, or for that address, even for a right password; never per username alone, so
nobody can stop someone's sync by missing on purpose. A check tries the person's passwords for that
app the last used first, 10 at most (one scrypt each). A wrong password costs as much time as a
right one. Apps cache a good answer for a minute (keyed by a hash of the username,
password and app) and never keep the password. `write` includes reading.

## Coding agents (MCP)

OwnWing is the OAuth authorization server of the MCP gateway (`https://mcp.<domain>`, the `mcp`
application, `tools/agent/design/mcp.md` § 2 and § 6; `apps/auth/server/src/agents.rs`). A coding agent
(Claude Code, any MCP client) registers itself, the person connects it in the browser, and the
gateway trades its token for each app's. Agents live in `data/agents.json` (mode 600), not in the
applications registry: one record per registration, connected to one person.

**Metadata.** `/.well-known/oauth-authorization-server` (RFC 8414) is the discovery document; both
it and `/.well-known/openid-configuration` name `registration_endpoint` (`/oauth/register`) and
`introspection_endpoint` (`/oauth/introspect`); `scopes_supported` adds `mcp`.

**Registration** (RFC 7591), open, `POST /oauth/register` (JSON):

```
{client_name, redirect_uris:[…], grant_types?, response_types?, token_endpoint_auth_method?, client_uri?, software_id?, software_version?}
  201 {client_id:"ag_<20>", client_id_issued_at, client_name, redirect_uris, grant_types:["authorization_code","refresh_token"],
       response_types:["code"], token_endpoint_auth_method:"none", scope:"mcp"}
  400 {error:"invalid_redirect_uri" | "invalid_client_metadata", error_description}
  429 {error:"too_many_requests"} + Retry-After      10 registrations per address per hour
```

Public clients only (PKCE S256, no secret). Redirect addresses (1–5): `http://127.0.0.1[:port]/…`,
`http://localhost[:port]/…`, `http://[::1][:port]/…` (RFC 8252 § 7.3), or a private-use scheme
named as a reverse domain, with a dot (`com.example.agent:/cb`, § 7.1); besides those only
`cursor:` (Cursor's own), and **OwnWing's code page**, exactly `<issuer>/agent/code`: for an agent on
another computer than the browser (over SSH), the code goes to that page (`?code&state&iss`, or
`?error…`), which shows `<code>#<state>` for the person to paste into the agent; such a code lives
five minutes (others one minute), and the agent's `remote` is true (`agents.json`: the consent page
and Connected agents say "On another computer"). No other https address, nor a scheme a browser may answer (`microsoft-edge:`,
`googlechrome:`, `javascript:`, `data:`…). A loopback address matches on **any port**, host and
path exact; every other one exactly. A
registration is **pending** until a person connects it; one unused for **30 days** (no sign-in,
token, exchange or action) is removed, connected or not; at most 200 pending are kept.

**Authorization** (`GET /oauth/authorize`, client id `ag_…`): `response_type=code`, `state`, PKCE
S256, and **`resource=https://mcp.<domain>`** (RFC 8707; `/` or `/mcp` after it accepted) are
required; `scope` and `nonce` are ignored (the consent page decides). Not signed in → `/signin`. Pending (or `prompt=consent`)
→ `/agent?client=<id>&return=<this request>`, the consent page. Connected to someone else →
`error=access_denied`. Connected to them → a code straight away. The gateway off (its application
disabled) → `error=invalid_target`.

**Token** (`POST /oauth/token`, `client_id=ag_…`, no secret): `authorization_code` (+
`code_verifier`, the same `redirect_uri`) or `refresh_token`; `resource`, when sent, must be the
gateway. The answer: `{access_token, token_type:"Bearer", expires_in:3600, refresh_token:"hrt_…",
scope:"mcp files:write photos:read id:admin"}`, no ID token. Refresh tokens rotate like the phone's
(idle 30 days, 180 at most; reuse ends every token of the agent). `POST /oauth/revoke` takes an
agent's token (RFC 7009).

**The agent's access token** is a JWS signed with OwnWing's key, bound to the gateway, one hour:

```
{"iss":"https://ownwing.example.com", "sub":"owner", "aud":"https://mcp.example.com", "iat", "exp", "jti",
 "client_id":"ag_…", "scope":"mcp photos:read id:admin", "act":{"sub":"agent:ag_…","name":"Claude Code"},
 "name", "usr", "auth_time"}
```

It is **not** an OwnWing token (no `amr`, a lifetime past 300 s, `:` in its scope): every app's
verifier refuses it. The gateway may read it locally (signature, `iss`, `aud` with or without `/mcp`,
`exp`), but OwnWing also keeps it live: introspection, the exchange, `/internal/mcp/apps` and
`/internal/mcp/audit` refuse it the moment the agent is disconnected, edited scopes count at once.

**Scopes**: `mcp` (always), `<app>:read` or `<app>:write` per app given, `id:admin` (an admin's
agent with "Administer OwnWing" on). The gateway reads them by introspection, the agent's grant
as it is now (an edit counts at once).

**The consent page** (`/agent`, web; the person's browser session):

```
GET  /api/agents/consent?client=<id>&redirect=<the request's redirect_uri>
       → {agent, redirect, software?, apps:[{id, name, detail, icon, color}], canAdmin, connected, fresh}
       400 when redirect isn't one of the agent's
POST /api/agents/consent {client, redirectUri, apps:{<app>:"read"|"write"}, admin} → {agent}
       a sign-in in the last 5 minutes (the step-up), else 403 {reauth:true}; 403 when connected to someone else;
       400 when redirectUri isn't one of the agent's
POST /api/agents/consent {client, deny:true, redirectUri, state} → {redirect}   (error=access_denied at the agent's address)
```

The page shows `redirect`, the exact address the request being approved sends the code to (the
agent's `host` and `loopback` come from it), and connecting binds the agent to it: from then on it is
the agent's only redirect address (a loopback one still on any port).
`apps` are the web apps the person can open (core and extensions, the registry's order; never the
gateway); an app left out is off. `core`: OwnWing's own app (not an extension); the launchers group by it. `admin` only for an admin.

**Connected agents** (Sign-in & security › Connected agents, web and iPhone; a browser or the phone):

```
GET    /api/account/agents → {agents:[agent], apps:[…as above], canAdmin}
PATCH  /api/account/agents/<id> {apps, admin} → {agent}     fresh check (the phone: X-OwnWing-Step-Up)
DELETE /api/account/agents/<id> → {}                         its tokens end at once
agent = {id, name, host, loopback, clientUri?, apps:{<app>:"read"|"write"}, admin, scopes, createdAt,
         connectedAt?, lastUsedAt?, lastAction?:{at, app, tool, targets:[…], result}}
```

Pausing or removing a person (and an admin's "sign out everywhere") disconnects their agents.
Sample: `agents.json`.

### The gateway (the `mcp` application)

A confidential client seeded like a core app (`https://mcp.<domain>/auth/callback`, no scopes, so
no launcher tile); its secret is `OWNWING_ID_MCP_SECRET_FILE` (`./ownwing init` makes
`secrets/id/mcp_client_secret`; the gateway mounts the same file). It authenticates with HTTP Basic
(`mcp:<secret>`) or `client_id` + `client_secret`.

```
POST /oauth/introspect token=<agent's access token>                         RFC 7662
  200 {active:true, token_type:"Bearer", client_id:"ag_…", sub, username, name, scope:"mcp photos:read …",
       aud:"https://mcp.<domain>", iss, exp, auth_time, act:{sub:"agent:ag_…", name}} | {active:false}
POST /oauth/token grant_type=urn:ietf:params:oauth:grant-type:token-exchange
     subject_token=<agent's access token> subject_token_type=urn:ietf:params:oauth:token-type:access_token
     audience=<app id> | id (OwnWing itself; also ownwing-id)   scope=<the agent's <app>:read|write words>?
  200 {access_token:<OwnWing token>, issued_token_type:"urn:ietf:params:oauth:token-type:jwt", token_type:"N_A", expires_in:120, scope}
  400 invalid_grant (token dead, agent disconnected) | invalid_target   403 access_denied (not given that app, or the person lost it)
```

The exchanged token is an OwnWing token for that one app, 120 seconds: `amr ["device"]`, no nonce
(verified like the phone's), `sid` `a_<client id>`, `scope` the person's own scopes there, `access`
`read` or `write` (what the agent was given; `scope` in the request may only narrow it to `read`) and `act` `{sub:"agent:<client id>", name}`. An app
treats `access:"read"` as read-only whatever `scope` allows, and records `act` as the actor
("Alice, through Claude Code"). For `audience=ownwing-id` (OwnWing's own tools): `scope`
`account`, plus `admin` with `access:"write"` when the agent has `id:admin` and the person is an admin.

### The gateway's registry (internal)

```
GET http://id:3000/internal/mcp/apps   Authorization: Bearer <the agent's access token>
  200 {ok:true, data:{apps:[{id, name, core, mcp}]}}   401 {error:"invalid_token"}   404 through the proxy (from it, or carrying a forwarded address)
```

The apps the agent was given that the person may still use, in the registry's order, each with its
own MCP endpoint on the stack's network (a core app: its events address + `/mcp`,
`http://photos:8080/mcp`); then `{id:"id", name:"OwnWing", core:true, mcp:"<OWNWING_ID_INTERNAL_URL>/mcp"}`
for an admin's agent with `id:admin`. An extension is listed while its manifest has `mcp`
(`{"path":"/mcp"}`, path optional): `core:false`, `mcp` = `http://<its service><path>`, e.g.
`http://sample-notes:3000/mcp`, read from the manifests OwnWing has loaded (a removed extension is gone
at once). The consent screen offers only extensions that have it. The token the gateway then exchanges
for it is an app token like any other (`audience` its id, `scope` the person's roles, `access`, `act`).

### OwnWing's own MCP server (internal)

```
http://id:3000/mcp   streamable HTTP, rmcp; 404 through the proxy (and Caddy)
  Authorization: Bearer <OwnWing token, aud "ownwing-id", act {sub:"agent:ag_…"}, access read|write>   (the gateway's exchange)
  401 no, bad, expired or wrong-audience token, or the agent is no longer connected to that person   403 no `act`, or no `account` scope
```

Tools `whoami`, `list_apps` for every connected agent; `list_people`, `invite_person`, `set_roles`,
`pause_person`, `list_app_passwords`, `revoke_app_password`, `audit_log` and the resource
`ownwing://id/person/<sub>` only when the token has the `admin` scope (the consent's "Administer
OwnWing") and the agent still holds it and the person is an admin now (tools answer `forbidden`,
the resource "not found"). A change needs `access` `write` (`read_only`) and a sign-in within the last half
hour (`step_up_required`, "confirm it in OwnWing"), as the web's admin pages do. The tools call the
web admin's functions (`admin.rs`), so the audit entry is the web's with `detail {by: "<person>,
through <agent>", through {agent, name}}`. Never in an answer: passcodes and their hashes, passkeys,
two-step secrets, tokens (the invite link, shown once, is the one-time exception). Snapshot of the
tools: `packages/contracts/mcp/id.json`.

### Audit entries (internal)

```
POST http://id:3000/internal/mcp/audit {sub?, agent?, app, tool, targets:[ids], result}
  Authorization: Bearer <the agent's access token>                (the gateway: who and which agent from the token, `app` named)
  Authorization: Bearer <the agent's OwnWing token for an app>    (an app: who, agent and app from it, ≤ 10 min after it expired)
  Authorization: Basic mcp:<secret> with sub, agent ("agent:ag_…"), app
  200 {ok:true}   400 the body names another agent or person   401 bad token or client   404 unknown agent, or through the proxy
```

Each call is an `agent.call` line in the audit log (the person as actor; `detail {agent, name, app,
tool, targets, result}`) and becomes the agent's `lastAction`. Like `/internal/app-passwords/verify`,
only on the stack's network. Other audit events: `agent.register`, `agent.signin`, `agent.connect`,
`agent.edit`, `agent.deny`, `agent.revoke`.

## People, setup links and the account

```
GET  /api/me → {signedIn, authTime, amr, hasPasskeys, user:{sub,username,name,kind}, apps:[{id,name,detail,url,scopes}],
                sites:[{id,name,url}], admin, theme, locale, mfa} | {signedIn:false, hasPasskeys, setupNeeded}
GET  /api/setup → {needed}            a new install has nobody until its owner is set up
POST /api/setup {code, name, username, passcode, device?} → signed in as the owner (admin, every app)
     code: the one-time link the server prints in its log, /setup#<code>, 15 min (`ownwing-id setup-link`
     makes a new one); 403 wrong or expired code, 410 once the owner exists (closed for good).
     No passcode lives in any file: passcodes are scrypt hashes in users.json.
GET  /api/welcome?code → {user, purpose:"invite"|"reset", expiresAt}       the link is /welcome#<code>
POST /api/welcome {code, passcode} → signed in (the code is single use, 72 h; passcode ≥ 8 characters)
POST /api/account/passcode {current, passcode}      not for a child account
GET  /api/account/activity → {events}              their own sign-ins and changes (activity.json)
/api/admin/people (GET, POST {username,name,kind,apps?} → {person, setupLink, expiresAt}),
/api/admin/people/<sub> (PATCH {name?,kind?,apps?,groups?,quotaBytes?}; removing them: /erase, § Across the apps),
/api/admin/people/<sub>/{suspend,resume,reset {signOutEverywhere?,forgetPasskeys?,forgetTotp?}},
/api/admin/roles (GET {apps:[{id,name,detail,ready,scopes:[{id,label,adminOnly}],defaults:{admin?,member?,child?,guest?}}],roles},
     POST {app,name,scopes}), /api/admin/roles/<id> (PUT, DELETE),
/api/admin/audit?sub&before&limit
```

Account and admin routes take the browser session or the phone's bearer. Admin changes need a fresh
sign-in: within 30 minutes on a browser, or a step-up token from the phone (above); otherwise 403
`{reauth:true}` (the web sends the browser to `/signin?return=…`, which replaces this browser's
record). The owner can't be paused, demoted or removed; there is always an admin. Break-glass:
`docker compose exec id ownwing-id recover <username>` prints a setup link (and turns two-step codes off).
Samples: `people.json`, `catalog.json` (`GET /api/admin/roles`).

## Applications and groups (admin)

```
GET   /api/admin/apps → {apps:[{id, name, kind: web|native|proxy, redirectUris, postLogoutUris,
        clientAuth: none|secret, hasSecret, idTokenSeconds (30–300), accessTokenSeconds, refreshIdleDays,
        refreshMaxDays, consent: implicit|explicit, multiUser, eventsUrl, sessionLogout, enabled, updatedAt,
        people, scopes, builtin, host?, allow?, icon?, color?, npmSnippet?}]}     (applications.json)
POST  /api/admin/apps {id, name, host}             a protected site (below)
PATCH /api/admin/apps/<id> {name?, redirectUris?, postLogoutUris?, idTokenSeconds?, accessTokenSeconds?,
        refreshIdleDays?, refreshMaxDays?, consent?, multiUser?, eventsUrl?, sessionLogout?, enabled?, allow?,
        icon?, color?} → {app}
DELETE /api/admin/apps/<id>                        a protected site not named in the configuration (`builtin: false`)
POST  /api/admin/apps/<id>/secret {remove?} → {app, secret}                  secret shown once (app-secret.json)
GET   /api/admin/groups → {groups:[{id: "g_…", name, apps:{app: role}, members:[sub], createdAt}]}  (groups.json)
POST  /api/admin/groups {name, apps, members?}   PUT /api/admin/groups/<id> {name, apps, members?}   DELETE …
```

`data/applications.json` is the only source of the applications. A new install seeds it from its
configuration (`apps/auth/README.md` § Configuration): each web app at `https://<its host>` with its
events address, the phone (`ownwing-ios`: native, public, refresh 60 days idle / 180 at most) and the
protected sites named in `OWNWING_PROTECTED_SITES`. An extension registers from its manifest
(`ownwing-extension.json` in `OWNWING_EXTENSIONS_DIR`, schema
`extensions/schema/ownwing-extension.schema.json`) on every start: `https://<host>.<domain>` (or
`OWNWING_HOST_<ID>`) + `auth.redirect` / `auth.postLogout`, events at `http://<service>` +
`auth.events` (so `POST http://pomodoro:3000/auth/events`), and its roles; a manifest that changes
updates its application except for what an admin changed. An application may carry a launcher `icon` (an https address) and
`color` (`#RRGGBB`), also set by `PATCH`. A person's scopes in an app = their own role's ∪ their groups' roles',
limited by their kind. Turning an app off or owner-only, and changing a group, send `revoke` to
whoever it changes.

## The launcher

Every app a person may open, core apps and extensions alike, for the web apps' switchers and the
iPhone's hub (`tools/agent/design/extensions.md`). Sample: `apps.json`.

```
GET https://<id host>/api/apps        the browser session cookie, or Authorization: Bearer <the phone's access token>
  → {ok, data:{apps:[{id, name, url, icon, color, core, languages?, ui?, mark?}]}}
  → 401 {ok:false, error}             not signed in
```

- `id` is the client id (the token audience for this app), `name` what to show, `url` the app's
  public origin (`https://photos.example.com`, no path: its first redirect address's origin),
  `icon` an absolute address of a square SVG (OwnWing's own `/icons/<app>.svg` for the core
  apps; an extension's manifest icon, which OwnWing serves at `/icons/ext/<id>.svg`; `app.svg`
  for others; or one an admin set), `color` its launcher colour `#RRGGBB` (an extension's
  `launcher.color`), `core` true for OwnWing's own apps, false for an extension (Home shows OwnWing's
  first), `languages` what it speaks besides English (§ Languages). `mark`, only on an extension with its own manifest icon (and no icon an admin set): the
  absolute address of that icon as a 192 px PNG (`/icons/ext/<id>.png`, public), for the phones, which
  draw no SVG; without it they draw the app's first letter on `color` (Home, the same on the web). A client reading an older server (no `core`) treats photos,
  files, notes, calendar, reminders and contacts as core. `ui`, only on an extension whose
  manifest has one: `{entry, accessory?, live?}`, the path (on `url`) of its first adaptive screen, of
  its accessory, a small document drawn on every screen (`packages/contracts/ui/README.md` § 2.1), and of its
  live document, what runs outside the app and its alerts (§ 2.2); the phones draw such an extension natively instead of opening Safari.
- Only enabled web apps the person has a role in and may use now (not an owner-only app for anyone
  else), in the registry's order. Protected sites aren't apps: they are in `/api/me` (`sites`).
- The phone takes `url` as the module's base address; `GET /api/account` and `/api/me` carry the
  same apps with their `scopes` and `detail`.

## Protected sites (the outpost)

A proxy application (`kind: "proxy"`, `host`, `allow: {admins, groups, people}`) is a site OwnWing
ID guards through an nginx proxy (`auth_request`); steps and snippet: `apps/auth/README.md`
§ Protecting a site. On the site's own host, proxied to OwnWing (`OWNWING_ID_INTERNAL_URL`):

```
GET /.ownwing-auth/check            (the proxy, internal) 200 + X-OwnWingLab-User/-Sub/-Kind/-Name, or 401
GET /.ownwing-auth/start[/<page>]   303 → https://ownwing.example.com/oauth/authorize?client_id=<site>&
                                    redirect_uri=https://<host>/.ownwing-auth/callback&… (PKCE), state
                                    in a signed cookie on <host> (Path=/.ownwing-auth, 10 min)
GET /.ownwing-auth/callback?code&state&iss   the code is spent inside OwnWing (the checks of
                                    /oauth/token); cookie `ow_site` (8 h, HttpOnly, Lax) → 303 /<page>
GET /.ownwing-auth/signout          drops it → /oauth/logout?client_id=<site>&post_logout_redirect_uri=https://<host>/
```

`ow_site` = `<expMs>.<authTime>.b_<browser>.<sub>.<mac>`, the MAC over the site's id and host: it is
no other site's, and it lives only while that OwnWing browser session does (checked every 15 s).
Whoever isn't on the site's `allow` gets `/denied?app=<site>`. Audit: `site.signin`,
`admin.app.create`, `admin.app.delete`.

## Keys

OwnWing keeps its Ed25519 private key in `secrets/signing_key` (0600). Apps get the public key by
configuration (`OWNWING_ID_PUBLIC_KEY`), not by fetching it, so an OwnWing server outage never weakens
checks. Rotating the key = a new key in OwnWing + the new value in each app's configuration,
then restart.

## Across the apps: search, storage, removing a person for good

The apps' side of each (what Photos, Files and the others answer, and the `X-OwnWing-Service` token
OwnWing sends them) is `packages/contracts/workspace/README.md`.

```
GET  /api/search?q=&limit=                   the session or the phone's access token → {groups:[{app,name,url,items}],unavailable}   (search.json)
GET  /api/hub                                the session or the phone's access token → {today:[…]}, Home's Today   (hub.json; packages/contracts/workspace § Home)
GET  /api/hub/thumb?app=&path=               the session or the phone's access token → a search hit's picture, from the app as the person
GET  /api/account/storage                    the person's own (session or the phone's access token)
GET  /api/admin/storage                      admin → {people:[…]}
GET  /api/admin/people/<sub>/storage         admin → {sub,total,quotaBytes,over,apps:[{app,name,bytes,items?}],unavailable}   (storage.json)
POST /api/admin/people/<sub>/erase {confirm:"<their username>"}   admin, fresh (X-OwnWing-Step-Up on the phone)
                                             → 202 the job; 400 the confirmation isn't their username; 403 the owner or yourself
GET  /api/admin/people/<sub>/erase           admin → the job, 404 none   (erase.json)
  job = {sub, username, state:"exporting"|"erasing"|"done"|"failed", archive:"<folder>",
         apps:[{app, name, exported, erased, error?}], error?, startedAt, finishedAt?}
```

## Notifications

Each person's feed, kept here, posted into by every app (`packages/contracts/notifications/README.md`,
ADR 0019; `server/src/notifications.rs`):

```
GET  /api/notifications?app=&since=&before=&limit=   the session or the phone's access token → {items,unread,apps,next}   (notifications/list.json)
POST /api/notifications/read  {ids?, app?}            → {unread}
POST /api/notifications/clear {ids?, app?}            → {unread}
GET  /api/notifications/settings                      → {apps:[{app,name,url,color?,on}]}   (notifications/settings.json)
PUT  /api/notifications/settings {app, on}
POST /internal/notifications                          an app on the stack's network: a core app with X-OwnWing-Internal-Key,
                                                      an extension by its address; never through the proxy
GET  /internal/notifications/person?sub=&app=         → {locale, on}
GET  /internal/notifications?sub=&app=…, POST /internal/notifications/read|clear {sub, app, ids?}   an app's own page, relayed
```

OwnWing posts its own as app `ownwing`: `device.new` (a phone or Mac signed in),
`agent.connected` (a coding agent was connected). A person removed for good loses their feed.

## Across the apps, continued

Removing a person for good: every app with an `eventsUrl` exports first, into
`<OWNWING_ID_ARCHIVE>/<username>-<YYYY-MM-DD>/<app>.zip`; a failed export stops the job before
anything is erased. Then each app erases, then OwnWing removes the person (the same as Remove:
never reused, signed out everywhere, passkeys forgotten). Audit: `admin.erase` (the archive folder
and each app's outcome).
