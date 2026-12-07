---
name: ownwing-stack
description: "Changes the OwnWing stack's files: compose.yaml and its profiles, the Caddyfile, the ./ownwing CLI, .env.example with docs/configuration.md, compose.extensions.yaml and overrides, adding a service or core app, other ports or an existing reverse proxy. Use when editing Docker Compose, Caddy sites or TLS, the ownwing script, an environment variable, the install flow, ports or data folders, or when something in the stack won't start or route. Running a live install: ownwing-deploy."
---

# The OwnWing stack

One Docker Compose project behind Caddy, driven by `./ownwing`, configured by `.env`. Every app
reads only environment variables (or `*_FILE` secrets) about the machine. Map of files, data,
wiring and known gaps: `tools/agent/trees/stack.md`.

## Add a variable

1. `.env.example`: the line, with a comment above it saying what it does and its default.
2. `docs/configuration.md`: a row `| \`NAME\` | default | what |` in the **same order**.
3. Use it in `compose.yaml` as `${NAME:-default}` (and in the app's own config).
4. `python3 tools/scripts/agent/config-docs.py` must pass.

## Add a service, or a whole core app

Most new apps should be **extensions**, with no stack edits at all (`ownwing-extension-new`).

1. `compose.yaml`: the service following the rules below, its profile (a new profile also goes in
   `COMPOSE_PROFILES` handling in `cmd_init` and `sync_env`'s `OWNWING_APPS`), the `x-ownwing-id`
   environment if it signs people in, its public URL variable.
2. A public app also: `OWNWING_HOST_<APP>` in `.env.example`, `docs/configuration.md` and the `caddy`
   service's environment; a `Caddyfile` site shaped like Files' (`import site`, `import down`,
   `reverse_proxy <svc>:<port>` with `import upstream`); the variable in the `stack` check's
   `caddy validate` run in `tools/scripts/agent/checks.sh`; `OWNWING_HOST_<APP>`,
   `OWNWING_EVENTS_<APP>` in the `id` service, and the app in OwnWing
   ID's catalogue (`apps/auth/server/src/env.rs`, `users.rs`: `ownwing-id`).
3. `./ownwing`: `make_dirs` (data folders), `make_secrets` (secrets), `print_urls`,
   `cmd_backup`/`cmd_restore` (its database or state), `help_init`/`cmd_help` if options change.
   Internals: [references/cli.md](references/cli.md).
4. `tools/agent/trees/stack.md` (Files, Data, Wiring) and `tools/agent/MAP.md` if the picture changed.

## Check

```sh
tools/scripts/agent/checks.sh stack        # bash -n ownwing, config-docs.py, compose config (.env.example),
                                     # the extensions' stack files, caddy validate of the Caddyfile
./ownwing ext check extensions/pomodoro
```

A real run only on a throwaway install (`tools/agent/trees/stack.md` § Testing it on a machine):
`COMPOSE_PROJECT_NAME=ownwing-test`, ports 18080/18443, scratch data and users folders; then
`./ownwing down` and remove them. Docs that change with the stack: `docs/install.md`,
`docs/configuration.md`, `docs/backup.md`, `docs/troubleshooting.md`. Finish with `ownwing-workflow`.

## Rules for every change

- **No `container_name`**, ever (several installs share a machine). Services reach each other by
  service name on the one shared network (`id:3000`), never a host IP.
- **Only Caddy publishes ports** (`OWNWING_HTTP_PORT`/`OWNWING_HTTPS_PORT`, bound to `OWNWING_BIND`).
- Every service: `<<: *hardened` (restart, `no-new-privileges`, `cap_drop: [ALL]`, log limits),
  `user: "${OWNWING_UID:-1000}:${OWNWING_GID:-1000}"`, `read_only: true` with `tmpfs` where needed,
  a `profiles:` entry, a healthcheck where it can have one (`./ownwing up` waits for them).
  Back-room services (databases, ML) on an `internal: true` network of their own.
- Data under `${OWNWING_DATA}/<app>/`, people's files under `${OWNWING_USERS}`; secrets as files in
  `${OWNWING_DATA}/secrets/<app>/` made by `make_secrets` (600), mounted read-only, never in `.env`.
- Every public address ends with `${OWNWING_URL_PORT:-}` (`:<port>` when HTTPS isn't on 443).
- **No default names a real machine**: generic (`ownwing.localhost`, `./data`) or required with a
  clear message.
- Managed values (`COMPOSE_FILE`, `OWNWING_URL_PORT`, `OWNWING_APPS`, `OWNWING_APP_FOLDERS`) are
  written by `./ownwing`: never by hand or in docs examples. `OWNWING_APP_FOLDERS` comes from the
  added extensions' manifests (`<id>=<Folder>[:ro]`, `:ro` when `storage.managed`), passed to the
  `files` service so each per-person folder is an app folder in Files.
- An extension's database is backed up through its manifest's `backup` (service, dump, restore,
  folders to skip), never through code in `cmd_backup` that names it (`tools/agent/design/extensions.md`
  § The contract with OwnWing).
- No secret, and no path only one machine has, in a committed file (`.env.example` included).
- Never touch a live install's containers, ports (80/443, its proxy's) or data while testing.
- An extension's compose file gets no ports, networks or fixed name (`ext add` warns about ports;
  the stack's network is joined by default).

## Read when

- [references/cli.md](references/cli.md): changing the `./ownwing` script (Bash 3.2 rules, helpers,
  `ext`).
- [references/proxy.md](references/proxy.md): other ports, an existing reverse proxy, an extra
  protected site.
- The header comments of `compose.yaml` and the `Caddyfile`, `./ownwing --help`; the why:
  `tools/agent/design/ownwing.md` §§ One stack, The configuration contract; extensions joining:
  `tools/agent/design/extensions.md` § The contract with OwnWing.
