# `/ownwing init`: set this machine up

From a fresh clone to a running OwnWing: the person answers a handful of questions and types only
their own passwords; you do the rest. **Read the machine first, ask only what it can't tell you,
say what you'll do, then do it.** Talk about their things (their drive, their photos, their
phone), not variables; the flags and file names are for you.

**Run again** (`.env` exists): it's a change, not a new install. Show the current choices (`.env`,
`local/AGENTS.md` § This install), ask what they want different, and never reopen the rest.
Secrets are never replaced by `init`.

## 1. Read the machine (no questions yet)

Run these at once, all read-only, and keep the answers for step 2:

| Look at | How | For |
|---|---|---|
| Docker, Compose, tools, ports, disk, names | `./ownwing doctor` | what's missing |
| The system | `uname -sm`; `/etc/os-release` or `sw_vers`; memory (`free -g`, `sysctl -n hw.memsize`); CPUs | Photos needs ~6 GB more; its models run on x86-64 |
| The drives | Linux: `lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINTS,LABEL` and `df -h`; Mac: `df -h` and `diskutil list` | where people's files go: the big mounted data drive, not the system disk |
| A NAS | `/volume1` (Synology), `/mnt/user` (Unraid), `/mnt/<pool>` (TrueNAS), `/share` (QNAP), `/srv` | its data volume and how shares are laid out |
| Ports 80 and 443 | `docker ps --format '{{.Names}}\t{{.Image}}\t{{.Ports}}'`; `ss -ltnp` or `lsof -iTCP -sTCP:LISTEN` | an existing proxy (Nginx Proxy Manager, Traefik, Caddy) |
| An Intel GPU | `ls /dev/dri/renderD128` | Photos' transcoding and models |
| The network | `hostname`; the LAN address (`hostname -I`, `ipconfig getifaddr en0`); `tailscale status` if installed | the address other devices use |
| An earlier run | `.env`, `local/AGENTS.md`, `./ownwing status` | settled choices |

**Docker missing or not answering**: give the exact steps for this system and let the person run
them (in Claude Code they can type `! sudo …` in the prompt). Linux: Docker Engine from
docs.docker.com/engine/install (or `curl -fsSL https://get.docker.com | sh`), then
`sudo usermod -aG docker $USER` and a new login; a Mac: Docker Desktop; a NAS: its package center
(Container Manager, Docker). Also `jq` and `python3` if `doctor` says so. Then run `doctor` again.

## 2. Ask: one round, at most four questions

Recommend an answer for each from what step 1 found, first in the list. In Claude Code use
`AskUserQuestion` (the recommended option first, marked "(Recommended)"); elsewhere, numbered
questions in one message with the recommendation stated.

1. **Who uses it, from where?**
   - *Just this computer*: `ownwing.localhost`, no DNS, `--bind 127.0.0.1`. A laptop's default.
   - *Devices at home*: a home-network name (`home.arpa` is reserved for exactly this), the
     install's own certificates, a DNS record on the router or Pi-hole. A server's or NAS's default.
     A phone away from home reaches it over a VPN such as Tailscale.
   - *From the internet*: a domain they own pointing at this machine, Let's Encrypt (an email),
     ports 80 and 443 open to the internet. **Not recommended yet, and never the recommendation**:
     OwnWing is an ongoing project, so say its apps shouldn't be exposed to the internet yet and
     offer a tailnet (`docs/tailnet.md`) for away from home. Only on their insistence, after that.
2. **Where do people's files live?** List the drives found (size, free space, filesystem), the
   big data drive first, as `<mount>/ownwing/users`. Say that existing files there stay as they
   are and show up in Files and Photos. Apps' data (databases, thumbnails) goes in `./data`
   unless they want it on the drive too; an SSD is best for it.
3. **Which apps?** (several at once) Photos (say how much memory it takes and whether this
   machine has it), Notes, Calendar and Reminders (one app, `calendar`), Contacts, and each extension in
   `extensions/*/` from its manifest's `name` and `description`. OwnWing ID, Files and the MCP
   gateway always run.
4. **Your username**: the owner's account (default: their login name, lowercase).

Ask a short second round only for what the answers opened: the domain name and the Let's Encrypt
email (*from the internet*), the home domain if not `home.arpa`, ports 80/443 taken (*other ports*:
`--http-port 8080 --https-port 8443`, or *behind your proxy*: § Behind a proxy), the GPU (*use
it?* when `/dev/dri` exists and Photos is on).

## 3. Say the plan, get a go

A short table: the address (`https://id.<domain>`), people's files, apps' data, the apps,
certificates, ports. Then: "The first start builds every app from source: about 15 to 40
minutes. Go?" Nothing changes before the yes.

## 4. Build

1. **The drive's folder.** Check it's really mounted (`findmnt -T <folder>` on Linux) and
   writable. When creating it needs root, give the person the line to run:
   `sudo mkdir -p <folder> && sudo chown $(id -u):$(id -g) <folder>`.
2. **Write the settings and secrets:**
   ```bash
   ./ownwing init --yes --domain <domain> --data <data> --users <users> --owner <username> \
     --apps <photos,notes,calendar,contacts|none> [--bind 127.0.0.1] [--acme-email <email>] \
     [--http-port <n> --https-port <n>] [--gpu]
   ```
3. **Start it**: `./ownwing up`, in the background (the first build is long). Every few minutes,
   tell them where it is in a line (building Photos, starting OwnWing ID). If it stops: read
   `./ownwing logs <service>` and `docs/troubleshooting.md`, fix the cause, run `up` again.
4. **Each extension they picked.** Show what it asks of the machine first (read its
   `ownwing-extension.json`: name, roles, settings; its `compose.yaml`: mounts, devices,
   ports, a root user), get a yes, then `./ownwing ext add extensions/<folder> --yes`.
5. **Check**: `./ownwing doctor` and `./ownwing status`, every line green.

### Behind a proxy

When something they keep already owns 80 and 443: either other ports (above), or no Caddy, with the
apps on the proxy's Docker network: set `OWNWING_PROXY_NETWORK` and `OWNWING_PROXY_HOST` in `.env`
after `init` (`docs/install.md` § Behind a proxy you already run), then give them, per app, the
proxy host to add (`id:3000`, `files:8080`, `photos:8080`, `notes:8080`, `calendar:8080` for both Calendar and Reminders, `contacts:8080`, `mcp:8080`, each extension's service and port from its manifest, with websockets and
no upload limit). Read their proxy; never change it yourself.

## 5. Hand over

In this order, short:

1. **Create your account**: the one-time link `up` printed (or `./ownwing setup-link`), valid for
   15 minutes. Choose the username `<owner>` and a passcode, then add Face ID or Touch ID.
2. **Trust the certificates** (the install's own CA): `./ownwing ca`, and walk them through this
   computer's steps; other devices when they connect.
3. **Names at home**: the record to add, `*.<domain>` → this machine's LAN address, and where
   (the router's DNS, Pi-hole); for one laptop, the `/etc/hosts` lines instead.
4. **What next**: invite people (`/ownwing invite`), the iPhone app (`/ownwing iphone`), back up
   (`/ownwing backup`, plus their own backup of the people's-files folder), update later with
   `/ownwing update` or `npx ownwing update`.

## 6. Remember this install

Write `local/AGENTS.md` (git-ignored; keep what's there and add or update its
`## This install` section) so every later session starts from it: the date, the machine (system,
architecture, memory), the address and how names resolve, both folders and the drive behind them
(mount point, filesystem), the apps and extensions, certificates, ports or proxy, and anything
done by hand (sudo steps, DNS records, a proxy's hosts). Facts of this machine never go in a
tracked file.

## Rules

- The person types passwords, passcodes and sudo lines. Never ask them to paste one to you.
- Never format, partition, mount or unmount a drive, and never delete or move existing files.
- Never touch another service on the machine: read an existing proxy or install, don't change it.
- Never `docker compose down -v` or delete `<data>/`; never rotate OwnWing ID's signing key.
- Commit nothing: an install changes only git-ignored files (`.env`, `data/`, `users/`, `local/`).
