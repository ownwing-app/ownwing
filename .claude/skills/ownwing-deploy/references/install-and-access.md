# Installing, certificates, proxies

Read when setting up a new install, trusting its certificate on devices, or running it behind a
proxy that already owns 80/443. Changing the stack's own files for this: `ownwing-stack`.

## A new install

`./ownwing init` (or `--yes` with flags; `./ownwing init --help`), `./ownwing up`, then the one-time
setup link it prints (`./ownwing setup-link` for a new one). `./ownwing doctor` checks Docker,
Compose ≥ 2.24, tools, ports, disk and names. Full guide: `docs/install.md`.

## Certificates

- Local CA (the default `tls internal`): `./ownwing ca` exports the root; each phone and laptop
  trusts it once (iPhone: also Certificate Trust Settings, `docs/iphone.md`). A backup carries the
  CA, so devices keep trusting a restored install.
- Let's Encrypt: `OWNWING_ACME_EMAIL`.

## Behind a proxy that owns 80/443 (Nginx Proxy Manager, Traefik)

- Give OwnWing other ports (`--http-port`, `--https-port`), or drop Caddy in a git-ignored
  `compose.override.yaml` and join the proxy's network (`docs/install.md` § Behind a proxy you
  already run).
- Sites the outpost guards: `apps/auth/README.md` § Protecting a site.
- After changing the HTTPS port or a core app's host, update that app's addresses in OwnWing ID ›
  Apps too (they were seeded at first start).

## Accounts

Lockouts and lost setup links: `docs/troubleshooting.md` § Accounts (`ownwing-id recover`).
