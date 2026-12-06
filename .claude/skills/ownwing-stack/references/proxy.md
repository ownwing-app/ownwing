# Other ports, an existing proxy, extra sites

Read when the stack must share a machine with a proxy that owns 80/443 (Nginx Proxy Manager,
Traefik), or guard an extra site. Operating an install this way: `ownwing-deploy`.

- **Other ports** (the simple route): `OWNWING_HTTP_PORT`/`OWNWING_HTTPS_PORT` before the first `up`.
  OwnWing ID seeds core apps' addresses only on first start; later, fix them in OwnWing ID › Apps.
- **Without Caddy**: `OWNWING_PROXY_NETWORK` (`compose.proxy.yaml`) turns Caddy off and joins the
  proxy's network; `OWNWING_PROXY_HOST` names the proxy's container there, the only peer whose
  `X-Real-IP` the apps believe (empty: every client has the proxy's address; `doctor` flags it).
  The proxy must pass `X-Real-IP` and allow large unbuffered uploads (the `Caddyfile` shows each
  app's needs). It may route `/internal/*`: those routes answer only the services holding their key.
  Documented in `docs/install.md` § Behind a proxy you already run; keep that section true when the
  stack changes.
- **An extra site behind OwnWing ID**: a `*.caddy` file in `data/caddy/sites/` with
  `import ownwing_protect` (`apps/auth/README.md` § Protecting a site).
