---
name: ownwing-deploy
description: "Runs a live or test OwnWing install with ./ownwing: update, back up, restore, roll back, install, the local CA, logs, status, doctor, a proxy that owns 80/443. Use when the task is about an install rather than code: deploy, ship to the server or NAS, update, upgrade, restart, roll back, restore, certificates, \"it's down\", \"sign-in broke after the update\". Not for editing compose.yaml, the Caddyfile or the ownwing script (ownwing-stack)."
---

# Running an OwnWing install

One Docker Compose project driven by `./ownwing`: Caddy (the only published port), OwnWing ID,
Files, optionally Photos, plus extensions. Deploying is a **separate step** from
committing: only when the task is about a live install, and with its owner's go.

**First read `local/AGENTS.md` if present**: that install's machines, proxy, data folders, deploy
routine and rollback habits (runbooks in `local/runbooks/`). It wins over anything generic here.

## Update

1. Say what will change (`git log` since the running commit).
2. Back up: `./ownwing backup <dir>` (an app or extension may migrate its database when it starts;
   OwnWing ID repairs old `data/` on start). An extension's database is saved by the dump its
   manifest's `backup` names (`extensions/<id>.dump.gz`; `tools/agent/design/extensions.md`). People's files (`OWNWING_USERS`) are not in it: they need their own
   backup tool.
3. Note OwnWing ID's signing key (on `*.localhost` add `--resolve id.<domain>:443:127.0.0.1`; a
   non-standard port goes in the URL):
   ```bash
   curl -s https://id.<domain>/.well-known/jwks.json | jq -r '.keys[0].x'
   ```
4. Tag the running images, so rolling back is a retag (built images are
   `<COMPOSE_PROJECT_NAME>-<service>`):
   ```bash
   docker compose images
   docker tag <project>-<service> <project>-<service>:rollback-<date>    # each built service
   ```
5. `./ownwing update` (git pull `--ff-only`, pull pinned images, `up --build`, wait for health);
   `./ownwing up --build` does the same without the pull.
6. Verify: `./ownwing status`; the JWKS `x` unchanged and equal to `OWNWING_ID_PUBLIC_KEY` in `.env`
   (if it changed, **stop** and restore `secrets/` from the backup: a new key signs everyone out
   of every app and phone); sign in on the web (passkey and passcode), open each app and each
   iPhone module. Logs: `./ownwing logs <service>`.
7. Record what is deployed where the install keeps it (its `local/`).

## Roll back

1. `docker tag <project>-<service>:rollback-<date> <project>-<service>` for each, then
   `./ownwing up` (no `--build`, so compose uses them).
2. If data was migrated (an extension's database, OwnWing ID's files): `./ownwing restore <backup dir>`
   (moves the current state to `<data>/before-restore-<date>`, restores, re-derives
   `OWNWING_ID_PUBLIC_KEY`, starts the stack).
3. Check the JWKS `x` and sign in again.

## Read when

- [references/install-and-access.md](references/install-and-access.md): a new install, the local
  CA on phones and laptops, Let's Encrypt, a proxy that owns 80/443, port or host changes,
  lockouts.
- `docs/backup.md`: what a backup holds and doesn't (people's files, caches, Photos' models,
  images), `./ownwing restore <dir> [--yes]`, moving machines. A restore does not restore `.env` or
  the extension list: compare with the backup's `env` and `compose.extensions.yaml` first.
- `docs/troubleshooting.md`, `docs/configuration.md` (every `.env` variable), `docs/iphone.md`.
- How the stack is wired: `tools/agent/trees/stack.md`; the contract: `tools/agent/design/ownwing.md`
  (§ One stack, § The configuration contract, § An install's own notes).

## Rules and don'ts

- Never delete, regenerate or rotate OwnWing ID's signing key (`<data>/secrets/id/`).
- Never touch another install's containers, ports or folders on the same machine; a test install
  gets its own `COMPOSE_PROJECT_NAME`, ports and folders (`tools/agent/trees/stack.md` § Testing).
- Don't deploy as a side effect of a commit, or from a branch the install doesn't build.
- Don't run `docker compose down -v`, delete `<data>/`, or `chown` across a live install's data.
- The person you work for types passwords, passcodes and sudo prompts; an install's hosts, IPs,
  paths and container names go in its `local/`, never the repo.
