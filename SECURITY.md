# Security

OwnWing guards people's photos, files, notes, calendars, contacts and sign-ins, and lets coding
agents work inside them, so security reports matter more than anything else here. Thank you for taking the time.

## Report a vulnerability privately

Please **don't open a public issue, pull request or discussion** for a security problem.

Use GitHub's private vulnerability reporting instead: on this repository, open **Security ›
Report a vulnerability**. Only the maintainers see the report, and we can talk it through and
prepare a fix and an advisory together there.

Please include what you can:

- what is affected (the app, the endpoint or screen, the commit or version);
- how to reproduce it, step by step, with the smallest setup that shows it;
- what an attacker gains, and what they need first (an account, a role, a network position);
- whether you'd like to be credited, and how.

We aim to answer within a week, and to tell you what we plan to do and when. Please give us a
reasonable time to ship a fix before you talk about the problem in public.

## Supported versions

Fixes land on the `main` branch and in the newest release; older releases get no separate patches.
Keep your install current with `./ownwing update`.

## Scope

In scope: the code in this repository.

- **OwnWing ID** (`apps/auth`): sign-in, passkeys, passcodes, two-step codes, the OpenID Connect
  flows, tokens and their verification, step-up, sessions, roles and the people page, the
  events it signs, the outpost.
- **The apps** (`apps/photos`, `apps/files`, `apps/notes`, `apps/calendar` with Reminders,
  `apps/contacts`) and the extensions in `extensions/`: getting at another person's data, escaping
  a person's folder, skipping a step-up, cross-site attacks, injection, share links that reveal
  more than they should.
- **The DAV layer** (`packages/crates/dav`: CalDAV, CardDAV and Files' WebDAV) and app passwords.
- **The MCP gateway** (`apps/mcp`) and `npx ownwing mcp` (`clients/installer`): coding agents' sign-in
  and tokens, per-app scopes and read/write grants, routing between people, the limits on one
  agent's calls, and the Vault and locked notes staying out of reach.
- **The stack**: `./ownwing`, `compose.yaml`, the `Caddyfile` and the defaults they set (a secret
  left weak or readable, a port opened that shouldn't be, a backup readable by others).
- **The phone apps** (`clients/ios/`, `clients/android/`): how they keep tokens, verify servers and
  handle step-up.
- **The Mac and Windows sync apps** (`clients/desktop/`): how they keep the sign-in, and how they
  handle files on disk.
- **The installer** (`clients/installer/`, `npx ownwing`): what it fetches and runs.
- **The SDKs** (`packages/sdk/`): token and event verification.

Out of scope:

- problems in third-party software OwnWing runs (Caddy, the base images, the optional machine-learning models): please report
  those upstream, though we'd like to hear if OwnWing's use of them makes things worse;
- extensions that aren't in this repository;
- an install whose owner changed the defaults to something unsafe (published internal ports,
  turned off HTTPS, shared secrets);
- attacks that need root on the server or an unlocked, compromised phone;
- denial of service by flooding a self-hosted server.

Not sure? Report it anyway, privately.
