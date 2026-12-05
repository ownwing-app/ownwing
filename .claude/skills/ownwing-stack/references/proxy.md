# Other ports, an existing proxy, extra sites

Read when the stack must share a machine with a proxy that owns 80/443 (Nginx Proxy Manager,
Traefik), or guard an extra site. Operating an install this way: `ownwing-deploy`.

- **Other ports** (the simple route): `OWNWING_HTTP_PORT`/`OWNWING_HTTPS_PORT` before the first `up`.
  OwnWing ID seeds core apps' addresses only on first start; later, fix them in OwnWing ID › Apps.
- **Without Caddy**: the install's own `compose.override.yaml` (git-ignored, added to
  `COMPOSE_FILE` when present) turns Caddy off and joins the proxy's network. The proxy must pass
  `X-Real-IP` and allow large unbuffered uploads (the `Caddyfile` shows each app's needs).
  Documented in `docs/install.md` § Behind a proxy you already run; keep that section true when the
  stack changes.
- **An extra site behind OwnWing ID**: a `*.caddy` file in `data/caddy/sites/` with
  `import ownwing_protect` (`apps/auth/README.md` § Protecting a site).
