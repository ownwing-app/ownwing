# 0016 · The sign-in is just OwnWing, at ownwing.<domain>

Date: 2026-12-06 · Status: accepted (owner's decision, 2026-12-06) · Amends: 0008, 0010

The owner, in their words: "let's remove the notion of OwnWing ID as I think it should be only
OwnWing, no need for ID, and let's change the proxy also to be ownwing.home.arpa".

Until now the one sign-in (`apps/auth`) had a product name of its own, **OwnWing ID**, and lived at
`id.<domain>`. People sign in to OwnWing; a second name for the same thing was one more word to learn.

## Decision

- **People read "OwnWing".** "Sign in with OwnWing", "your OwnWing account", "OwnWing › Single
  sign-on", in every language, on the web, the phones, the desktop apps, the docs, the site and the
  Store. Agent docs and code comments say "OwnWing" too, or "OwnWing's sign-in" (`apps/auth`) where
  the suite and the sign-in would be confused. "OwnWing ID" is a retired name (`docs-paths.py`).
- **Its default address is `ownwing.<domain>`** (was `id.<domain>`): the token issuer and the
  passkeys' site. `./ownwing` (`host_of id ownwing`), the server (`env.rs`, `url("id", "ownwing")`),
  `compose.yaml` and Pomodoro's compose file (the template every extension copies) default to it.
  No extension may take the id or the host `ownwing`.
- **The code keeps `id` as the component's name.** `id` says what it is (identity), the way `caddy`
  or `auth` (its folder) do; it isn't the product name. So these stay: the compose service `id`
  (`id:3000`, which proxies and the protected sites' snippets forward to), `OWNWING_HOST_ID`,
  every `OWNWING_ID_*` variable, `<data>/id/` and `<data>/secrets/id/` (the signing key's folder),
  the crate and binary `ownwing-id`, the reserved client id `ownwing-id` (a step-up audience), the
  MCP namespace `id`, the `id` and `id-server` catalogs, the backup's `id.tar.gz`, the Swift and
  Kotlin `OwnWingID*` types, `ownwing_id.rs`, `tools/agent/memory/ownwing-id.md` and the `ownwing-id` skill.

## Why the code names stay

0010's rule is one name per thing, and a code name follows the name people see. Here the name
people see becomes the suite's own, so the code needs a word for the component anyway, and `id`
already is one. Renaming it would move the folder that holds the signing key, change every app's
and every extension's pinned configuration and the SDKs' contract (`OWNWING_ID_*`, read by
extensions in their own repositories), and every proxy's forward host, for nothing a person sees.

## Not built

- **A redirect from the old host.** Keeping `id.<domain>` alive would be a legacy address. Nothing
  needs it: every app sends people to the issuer it is configured with, so the sign-in pages are
  reached at the new address from any app; only bookmarks and the phones' saved address pointed at
  the old one.
- **Passkeys that follow the move.** A passkey belongs to the host it was made on (OwnWing's relying
  party id is its own host), so every passkey made at `id.<domain>` stops working; a parent domain
  can't help (`home.arpa` is a suffix shared by every home network, and existing passkeys carry the
  old host anyway). WebAuthn's related origins would need the old host and relying party id kept
  forever: legacy, not taken.

## Consequences

- An install moves once (the owner's: a one-time step in its `local/`). Its issuer changes, so every
  browser, phone and desktop app signs in again; each person signs in with their passcode once and
  adds a new passkey; the phones and the Mac and Windows apps sign out and are given the new address.
  The proxy (Caddy does it by itself) gets a host for `ownwing.<domain>` with a certificate, and the
  old host goes.
- An extension whose compose file still defaults the issuer to `id.${OWNWING_DOMAIN}` must change
  that default (Pomodoro, the template, did here), or its sign-in fails the issuer check.
- The release notes say what people do (sign in with the passcode, add a passkey, give the phones
  the new address).
