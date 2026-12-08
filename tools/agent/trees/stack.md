# Tree: the OwnWing stack

Every app in one Docker Compose project behind Caddy, driven by `./ownwing`. Why and what for:
`tools/agent/design/ownwing.md` (§ One stack, § The configuration contract); extensions:
`tools/agent/design/extensions.md`; skills `ownwing-stack` (these files) and `ownwing-deploy` (an install).

**See it.** A throwaway install on other ports: § Testing it on a machine without touching a live
install (below). Checks: `tools/scripts/agent/checks.sh stack` (`bash -n ownwing`, `config-docs.py`,
`docker compose --env-file .env.example config --quiet`, the Caddyfile).

## Common changes

| Change | Where, in order | Gotcha |
|---|---|---|
| A configuration variable | `.env.example` (commented), `docs/configuration.md` (`tools/scripts/agent/config-docs.py` fails without it), the service's `environment:` in `compose.yaml` (shared block `x-ownwing-id`), the app's reader; `ownwing` `cmd_init` if it asks for it | no default names a machine; `COMPOSE_FILE`, `OWNWING_URL_PORT`, `OWNWING_APPS` and `OWNWING_APP_FOLDERS` are written by the CLI (`sync_env`) |
| A service | `compose.yaml` (a profile, `<<: *hardened`, `user: "${OWNWING_UID}:${OWNWING_GID}"`, no `container_name`, back services on an `internal: true` network of their own); a site in `Caddyfile`; its folders in `ownwing` `make_dirs` and `cmd_backup`/`cmd_restore` | only `caddy` publishes ports |
| A core app | the service as above, `OWNWING_HOST_<APP>` in compose's `id` environment, OwnWing's `apps/auth/server/src/env.rs` `APPS` and `users.rs` `CORE` | OwnWing seeds its registry on first start only |
| A Caddy route | `Caddyfile` snippets `site`, `down`, `upstream`, `ownwing_protect`; extensions' sites are written by `ownwing` `write_ext_sites` into `data/caddy/sites/` | `./ownwing up` reloads a running Caddy (`caddy_reload`) |
| A data folder | its variable (`.env.example`, `docs/configuration.md`), compose.yaml's default under `OWNWING_DATA`, `ownwing` (`load`, `default_folders`, `make_dirs`, backup/restore), `docs/backup.md` | never create or chown a sealed folder (a container's user's) |
| A CLI command | `ownwing` (`cmd_<name>`, the `case` at the end, `cmd_help`); `docs/` | bash 3.2-safe (macOS) |
| A question `init` asks | `ownwing` `cmd_init` and `help_init`, `docs/install.md`, and the agent's setup: `.claude/skills/ownwing/references/init.md` (its question and its `init --yes` command) | the agent only ever runs `init --yes` with flags: every choice needs a flag |
| A Community apps command (`ext search`, `info`, `add <id>`, `update`, `publish`) | `ownwing` § Community apps (`community_*`, `ext_update*`, `ext_publish`; `ext_add` resolves an id with no `/`), `OWNWING_COMMUNITY_APPS_URL` (`.env.example`, `docs/configuration.md`), `tools/scripts/agent/test-community-apps.sh` (a fake index over `file://`, a local git source, a fake `gh`), `docs/extensions.md` § Get apps from Community apps, `.claude/skills/ownwing/references/run.md`; the index format and the Community apps repository: `tools/agent/design/community-apps.md` | the index's `ref` is a commit sha: an app is cloned into `<OWNWING_DATA>/community-apps/src/<id>` and copied (its `path` only) to `extensions/<id>` with `.ownwing-store.json`; `update` compares the folder with that commit and refuses local edits without `--force`; `ext list` reads the cached index only |
| An internal route (one service calling another's `/internal/…`) | the route checks `stack::ServiceKey::load("<callee>")` (`packages/crates/stack`; 403 without it); the caller sends `ServiceKey::load("<callee>").header()`; a new callee also goes in `ownwing` `SERVICE_KEYS`; `compose.yaml` mounts `secrets/service/<callee>` at `/run/service/<callee>` into the callee and each caller only; `tools/agent/design/ownwing.md` § Trust inside the stack | never mount a key into an extension; Caddy also answers 404 for `/internal/*` from outside, but the proxy's own (`compose.proxy.yaml`) may not |
| A server that reads the client's address | `stack::proxy::layer` outermost in its router, served with `into_make_service_with_connect_info`, `OWNWING_PROXY_HOST: caddy` in its `compose.yaml` environment and `${OWNWING_PROXY_HOST:-}` in `compose.proxy.yaml`; read the `X-Real-IP` header (rewritten) or the `stack::Client` extension | never read `X-Forwarded-For`, or `X-Real-IP` before the layer |
| An extension in the stack | its `compose.yaml` (`extensions/<id>/`), included through the git-ignored `compose.extensions.yaml` (`ext add`) | manifests reach OwnWing only on `ext add` |
| An extension's app folder or database backup | its manifest's `storage` (`perPerson`, `managed`) → `ownwing` writes `OWNWING_APP_FOLDERS` (passed to `files` in `compose.yaml`); its `backup` → `ownwing` `cmd_backup`/`cmd_restore` (`tools/agent/design/extensions.md` § The contract with OwnWing) | generic: the CLI reads manifests, never an extension's name |

## Files

| Path | What |
|---|---|
| `compose.yaml` | the stack. Profiles `core` (caddy, id, files), `photos` (photos, photos-ml), `notes` (notes), `mcp` (the MCP gateway, `tools/agent/trees/mcp.md`; on by default, no data folder). One shared network (the project's default, named after the project: `ownwing`); photos-ml sits on an `internal` back network of its own (an extension's back services likewise, in its own compose file). Only `caddy` publishes ports. No `container_name` (several installs on one machine). Images are built from `apps/*` and named `<project>-<service>` |
| `compose.gpu.yaml` | Photos on an Intel GPU (`OWNWING_GPU=1`) |
| `compose.proxy.yaml` | behind a proxy the install already runs (`OWNWING_PROXY_NETWORK`): Caddy off (a profile nothing turns on), the apps join that external network; OwnWing, Files, Photos, Calendar and Contacts (the servers that read the client's address) get `OWNWING_PROXY_HOST` from `.env` in place of `caddy`, and believe `X-Real-IP` only from that peer (`packages/crates/stack`; empty: from nobody, which `up` and `doctor` warn about); each extension's service (its manifest's `service`) joins that network through the generated `compose.extensions.proxy.yaml` (`write_ext_file`, rewritten on every `up`) |
| `Caddyfile` | one site per host, from `{$OWNWING_HOST_*}` (compose computes them from `.env`); `tls {$OWNWING_TLS}` = `internal` or the ACME email; snippets `site`, `down` (a page when an app is off), `upstream` (`X-Real-IP`), `ownwing_protect` (the outpost as `forward_auth`); `import /etc/caddy/sites/*.caddy` = `data/caddy/sites/` (extensions' sites and the owner's own) |
| `ownwing` | the CLI (bash, 3.2-safe): `init`, `up`, `down`, `status`, `logs`, `update`, `backup`, `restore`, `ca`, `setup-link`, `doctor`, `ext add/list/remove/check` |
| `.env.example` | every variable, commented; `init` turns it into `.env` (git-ignored) |
| `compose.extensions.yaml` | git-ignored, written by `./ownwing ext` (and on every `up`): `include:` of each added extension's `extensions/<folder>/compose.yaml`, and the `id` service's `OWNWING_HOST_<ID>` (each extension's public address, port included) so OwnWing registers it at the address Caddy serves. A folder already in `extensions/` is used in place whatever its name (`extensions/my-recipes` may hold `recipes`); one from elsewhere or a git URL becomes `extensions/<id>` |
| `compose.override.yaml` | git-ignored: an install's own changes (e.g. no Caddy behind an existing proxy, its network, host mounts) |
| `extensions/<id>/compose.yaml` | an extension as a stack member (`extensions/pomodoro/compose.yaml` is the plain one); its data in `<OWNWING_DATA>/extensions/<id>`; optional sidecars under a profile of its own |

`COMPOSE_FILE` in `.env` is kept by the script (compose.yaml + the gpu, proxy, extensions and
override files that apply), so plain `docker compose` in the repo root sees the same stack. So is
`OWNWING_URL_PORT`: `:<OWNWING_HTTPS_PORT>` when that isn't 443, else empty. Every public
address compose builds (`OWNWING_ID_ISSUER`, each app's own, OwnWing's `OWNWING_HOST_*`) ends
with it, so sign-in on a non-standard port works in a browser. OwnWing reads its manifests
only as it starts: `ext add` and `ext remove` start it again.

## Data

```
<OWNWING_DATA>/            absolute in .env (extensions' compose files resolve paths from their own folder)
  id/                        OwnWing (/data); id/extensions/<id>/ the manifests it reads
  photos/data/, photos/models/{geo,map}/
  files/
  notes/                     notes.db (sessions, sharing); people/<sub>/{notes.db,attachments/}
  caddy/{data,config,sites}/ certificates and the local CA; sites/ext-<id>.caddy
  extensions/<id>/           each extension's own data, secrets/session_secret (its backup's `skip` folders left out)
  secrets/id/{signing_key,session_secret,mcp_client_secret}   (600, never in git)
  secrets/service/{id,photos,contacts}   the keys to each service's /internal/ routes (folder 700, files 644: a service run as another user reads its mount; init, and up when missing)
<OWNWING_USERS>/<username>/{Photos,<an extension's app folder>,…}   people's files; .ownwing/photos = Photos' trash/originals
```

Each app's folder can live elsewhere (an install moved onto the stack keeps its own):
`OWNWING_ID_DATA`, `OWNWING_ID_SECRETS`, `FILES_DATA`, `PHOTOS_DATA` (compose.yaml's defaults are the layout
above; the CLI reads the same variables). A folder that belongs to a container's user and that the
CLI's user can't read ("sealed": an older OwnWing's `secrets/`, a Postgres folder) is never
created, chowned or written by `init`/`up`; `backup` reads every folder through links (run it as
root when some are sealed); `restore` refuses an install whose folders aren't all in `OWNWING_DATA`.
A root run chowns to `OWNWING_UID` only the folders it made itself.

Every container runs as `OWNWING_UID:OWNWING_GID` (init: the user running it), Caddy and
Postgres included, so all of the data and people's files belong to that user: `backup` and
`restore` never need root. Caddy listens on 8080/8443 inside its container (published as
`OWNWING_HTTP_PORT`/`OWNWING_HTTPS_PORT`) and keeps only `NET_BIND_SERVICE` in its capability
set, because the image's binary carries that file capability and the kernel won't exec it otherwise.
Its own redirects are off; the `http://` site redirects to `https://{host}:<published port>`.
The one exception is an extension that runs as root (its compose file asks, `ext add` shows it):
folders Docker creates for it belong to root.

## Known gaps (2026-12-01)

- OwnWing seeds the core apps' addresses into `data/id/applications.json` on its first start
  only: changing `OWNWING_HTTPS_PORT` (or a core app's host) later needs the address changed in
  OwnWing › Apps too. Extensions' addresses follow their manifests on every start.
- On a non-443 port, sites behind the outpost (`ownwing_protect`) still get a callback address
  without the port: `apps/auth/server/src/outpost.rs` builds `https://{host}` from the Host header
  minus its port.
- An extension's manifest and icon reach OwnWing only through `ext add` (copied to
  `data/id/extensions/<id>/`); `up` doesn't refresh them, so a changed manifest needs `ext remove`
  and `ext add` again.
- Photos runs without its models unless `PHOTOS_MODELS` holds them (no search, faces, places, map).
- Caddy's generated site for an extension routes only its manifest's `service`: an extension
  with more paths behind other containers (sidecars behind its own `forward_auth` check) needs
  those routes in a `*.caddy` file of the install's own, as its README says.
- `ext add` always copies the manifest for OwnWing, so it needs root when OwnWing's folder
  belongs to its container's user (sealed); so does `ext remove` to take it out again.

## Wiring

- Trust on the shared network (`tools/agent/design/ownwing.md` § Trust inside the stack,
  `packages/crates/stack`): `X-Real-IP` is believed from `OWNWING_PROXY_HOST` only (`caddy`, or
  the install's own proxy); `/internal/` routes need the callee's key, mounted at
  `/run/service/<callee>`: `id` into id, files, calendar, contacts (app passwords); `contacts` into
  contacts, calendar (birthdays); `photos` into photos, contacts (people and faces). No extension
  holds one; `ext add` flags an extension answering to a stack service's name.
- Apps reach OwnWing at `http://id:3000/oauth/token`; OwnWing posts events to
  `http://photos:8080`, `http://files:8080` and each extension's manifest `service` + `auth.events`.
  Photos reaches `photos-ml:8000`.
- `OWNWING_APPS` (which apps OwnWing seeds) follows `COMPOSE_PROFILES`.
- Photos' and Files' Dockerfiles build `FROM photos-dev:1` / `files-dev:1`: `./ownwing up` builds
  those toolchain images first when missing (`--build` rebuilds them; same tags as the apps' dev scripts).

## Testing it on a machine without touching a live install

```
COMPOSE_PROJECT_NAME=ownwing-test OWNWING_HTTP_PORT=18080 OWNWING_HTTPS_PORT=18443 \
  ./ownwing init --domain ownwing.localhost --data <scratch>/data --users <scratch>/users --owner tester --bind 127.0.0.1 --yes
./ownwing up
curl -k --resolve ownwing.ownwing.localhost:18443:127.0.0.1 https://ownwing.ownwing.localhost:18443/signin
./ownwing ext add extensions/pomodoro --yes   # Pomodoro (any other extension the same way)
./ownwing ext remove links                    # by id (the folder name works too)
./ownwing down; docker compose down --rmi local -v   # then remove the scratch folders and .env
```

Never the ports a live install uses (80, 443, its proxy's), and never its containers (`local/AGENTS.md` names them).
