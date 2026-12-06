# OwnWing ID: the design of the one sign-in

Decision record: `tools/agent/decisions/0008-sso-rebuild.md`. Spec: `packages/contracts/auth/README.md`. Code:
`apps/auth` (tree: `tools/agent/trees/auth.md`).

## What it is

OwnWing ID (https://id.example.com) is the only place anyone in the household signs in. The owner
asked for one sign-in everywhere (2026-11-29), then for it to be "more secure and well made …
inspired by authentik" (2026-11-30), then for nothing else to remain ("rely only on SSO",
2026-12-01). It takes **authentik's architecture, not its software**: flows made of stages,
policies bound to them, applications with OAuth2/OIDC providers, sessions, an outpost for sites
that can't sign in themselves, and an admin interface. It stays one small Rust binary with JSON
files: no Postgres, Redis or worker.

Each app has its own host, and a private domain may be a public suffix (the special-use ones are), so every app is its own site: no cookie is shared.
Everything goes through redirects (the browser carries a one-time code) or server to server.

```
 browser ──/oauth/authorize──▶ oidc.rs ──needs sign-in──▶ /signin ──▶ flows.rs: stages
   ▲   (code + PKCE)          │ codes (60 s, single use)                identification
   │◀── 303 ?code&state&iss ──┘ consent? ─▶ /consent                    passcode │ passkey
 app server ──POST /oauth/token──▶ ID token (an OwnWing token)             totp (policy.rs: lockout)
 phone ──/api/flows/native──▶ code ──/oauth/token──▶ refresh + access  login → a session
 phone ──/api/flows/stepup──▶ bio (Secure Enclave key) or passcode ──▶ 60-s token with acr
 proxy auth_request ──/.ownwing-auth/check──▶ outpost.rs (protected sites, own cookie per host)
 applications.rs (registry)   users.rs (people, kinds, roles, groups)   grants.rs (refresh families)
 browsers.rs / devices.rs (sessions)   audit.rs   events.rs (revoke, prefs, logout to the apps)
```

## Flows and stages (`flows.rs`)

A sign-in is a plan of stages decided as it goes, run by one executor (`POST /api/flows/<slug>`);
the state stays on the server for ten minutes under a random id, and the client only answers the
current challenge.

| Flow | Stages | Ends in |
|---|---|---|
| `authentication` (web; also the web's fresh check) | identification (a username, or a passkey) → passcode or passkey → TOTP after a passcode, if they have it | a browser session cookie |
| `native` (the OwnWing app) | identification → passcode → TOTP if they have it | a device session and an authorization code, redeemed with PKCE |
| `stepup` (a signed-in phone, now) | bio (its Secure Enclave key signs a challenge; the key needs Face ID) or passcode (→ TOTP) | a 60-second OwnWing token with `acr` and `auth_time` = now |

Identification never says whether a username exists (an unknown one goes to the passcode stage,
which burns a decoy scrypt). Five wrong codes end a flow. A passkey asks for no second factor: it
already is possession and biometrics. The setup, invite and reset pages are their own short
endpoints, one stage each.

## Policies (`policy.rs`)

- **Windows:** 10 tries per address (an IPv6 one counts as its /64) and 100 *wrong* answers for
  everyone per 10 minutes (a ceiling against guessing from many addresses). Right answers never
  count, and a passkey that verifies is never refused, so nobody can keep the owner out by trying.
  Starting a sign-in is limited per address too (30 per 10 minutes; the oldest unfinished go first).
- **Lockout per account:** 5 misses in a row (passcode or code) close that username's passcode stage
  for 1 minute, then 2, 4, 8, at most 15 per further miss; a right answer clears it, and a right
  passcode doesn't while a code is still owed. A passkey still signs in. Kept in `data/lockout.json`.
- **Access:** an app's token only for someone whose kind and roles (own or a group's) give a scope
  there, and for anyone but the owner only once the app is ready for everyone (`multiUser`).
- **Freshness:** `max_age` / `prompt=login` on the web; step-up on the phone; admin changes within
  30 minutes (web) or a step-up of the same session (phone).

## Applications and the OIDC provider (`applications.rs`, `oidc.rs`)

Every client is an application in `data/applications.json`, the only source, edited in Apps: exact
redirect URIs, sign-out addresses, public (PKCE) or confidential (a hashed secret), token lifetimes,
implicit or explicit consent, ready for everyone, events address, `sessionLogout`, on or off. The
four web apps, the phone (`ownwing-ios`: native, public, refresh 60 days idle / 180 at most) and the
protected sites are there from a new install's first start.

The provider: discovery; `authorize` with PKCE S256 required; `token` with `authorization_code`,
`refresh_token` (rotation, a 30-second retry window, reuse ends the family and its session and tells
every app) and RFC 8693 token exchange (the phone's access token → a module's OwnWing token);
`userinfo`, `revoke`, RP-initiated `logout`. **The ID token is an OwnWing token**, the one format every
app verifies (Ed25519, `scope` always present, `sid` the session, `acr` on step-ups). Codes and
access tokens live in memory; refresh families on disk as hashes.

Each web app is a public client: `/auth/login` keeps state, nonce and verifier in a cookie,
`/auth/callback` trades the code server to server at `http://id:3000/oauth/token` and checks
the ID token with the nonce. An app that runs one process per person behind a gateway lets the
gateway redeem the code (it must, to learn whose process the browser goes to) and hand the ID token
to that person's process.

## The phone

The OwnWing app runs the native flow (with the TOTP stage when asked) and registers its step-up key
with that passcode, keeps a rotating refresh token in the keychain behind Face ID and the access
token in memory, refreshes one at a time (two refreshes with the same token would look like a copy),
gets each module's OwnWing token by exchange and trades it at the module's `/api/auth/phone`, and signs
out by revoking. Its account and admin calls use the access token as bearer.

## Step-up

A server can't take "Face ID just happened" on the app's word. So the phone's Secure Enclave key
(`.biometryCurrentSet`, registered only with the passcode, so a copied token can't make one) signs
OwnWing ID's challenge, bound to its device and the audience, and OwnWing ID answers a 60-second
OwnWing token with `acr` "bio" (or "passcode" when typed) and `auth_time` = now. An extension's gate in
front of its most powerful screens may take only "bio"; an extension's unlock and sensitive actions and OwnWing ID's own admin changes take
either, within 60 s (120 s for OwnWing ID's own), for the session's own person.

## Sessions and revocation

A session is a browser (`b_<id>`, the cookie's record) or a device (`d_<id>`); codes, refresh
families and access tokens name it, and signing it out ends them all. The apps hear it through
events at their `eventsUrl`: `revoke` (every session of a person: pause, removal, reset with
sign-out, a change of kind, apps, role or group, an app shutting them out, a copied refresh token),
`prefs` (light or dark) and `logout` (one `sid`, only to apps marked `sessionLogout`). The outbox
retries for a day, and each app re-checks with OwnWing ID every 24 h, so a missed event is covered.
An app session counts as vouched for from its token's `iat`, so a token minted just before a revoke
starts nothing after it.

## People, groups, roles

People have a kind (admin, member, child, guest) and a role per app; a **group** gives its members
app roles too. Their scopes in an app = their own role's ∪ their groups' roles', limited by their
kind (a child never gets `purge` or `links`; only admins get an extension's `adminOnly` scopes).

## Protected sites (`outpost.rs`)

authentik's proxy outpost, inside OwnWing ID, for the sites that have no OwnWing sign-in (Uptime
Kuma, Portainer, Wazuh, a NAS's admin page). The proxy's `auth_request` (nginx) or `forward_auth` (Caddy) asks `/.ownwing-auth/check` on
each site's own host; whoever isn't signed in goes through a code flow with PKCE that OwnWing ID
redeems itself, and gets a cookie for that host alone, tied to their OwnWing ID browser session (so
signing out, pausing or leaving the site's allow list shuts it within 15 seconds). The owner pastes
one snippet per proxy host (`apps/auth/README.md` § Protecting a site). The proxy's own admin page and OwnWing ID
are never behind it.

## Admin

The web admin (admins; changes need a fresh sign-in): People (kinds, apps and roles, groups, pause,
reset with "turn off two-step codes"), Groups, Roles, Apps (applications and protected sites, the
proxy snippet, client secrets shown once), Activity (every sign-in, lockout, caught copy, admin
change). The phone has People and Activity; Groups, Apps and setting up two-step codes are web-only
for now (`tools/agent/parity.md`).

## What it guarantees

1. No token in any address: the browser carries only a 60-second, single-use code that is useless
   without the app's PKCE verifier.
2. A copied phone credential is caught (rotation) and short-lived (access tokens: ten minutes).
3. Guessing is bounded across restarts and per account, without a lever to lock the owner out.
4. A second factor for passcode sign-ins, for whoever turns it on.
5. A fresh Face ID on the phone is proof a server can check, not a header it must trust.
6. One code path for every sign-in check, on the web and the phone.
7. Exact redirect and sign-out addresses per application, edited and audited in one place.
8. The admin sites need an OwnWing sign-in and a place on their allow list.

## Not taken from authentik

Flows editable in a database (two flows and one owner don't need a flow designer), expression
policies, outposts as separate services, LDAP, SAML, SCIM, tenants and brands: each would add surface
without a use here.

## Not yet

- The protected sites' own LAN ports still answer past the proxy until each is published on 127.0.0.1.
