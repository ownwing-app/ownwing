# Running an install: the everyday commands

For the person who runs OwnWing. Read `local/AGENTS.md` § This install first (what `init` chose);
when it's missing, `.env` and `./ownwing status` say the same. Updates, backups and restores are
`ownwing-deploy`; setting up or changing a choice (domain, folders, ports) is `init`.

## Status

`/ownwing` alone, or `status`. Run `./ownwing status` and `./ownwing doctor`, then answer in a few
lines: is everything up, the addresses, and what's still open from `init`'s hand-over (no account
yet: `./ownwing setup-link`; the CA not trusted on a device; no backup yet; nobody invited). End
with the one or two commands that fit next (`invite`, `iphone`, `add`, `backup`).

## Add

- **Photos**: `./ownwing init --yes --apps photos`, then `./ownwing up`. Photos: check memory first
  (about 6 GB more, 10 GB with its models) and offer the GPU if `/dev/dri/renderD128` exists
  (`--gpu`). Its search, faces and map need the models: `apps/photos/docs/operations.md` § ML
  models.
- **An extension** (a folder in `extensions/`, another folder, or a git address): read its
  `ownwing-extension.json` and `compose.yaml` and say what it asks of the machine (its address,
  roles, settings, mounts, devices, a root user), get a yes, then
  `./ownwing ext add <folder or url> --yes`. Its required settings go in `.env` first. `./ownwing ext
  list` shows what's added; `ext remove <id>` takes one out (its data stays).
  Its per-person folder appears in Files as an app folder (read-only when the manifest says
  `storage.managed`), and `./ownwing backup` saves its database when the manifest names a `backup`.
- **An app from the OwnWing Store** ("add recipes from the Store", "is there an app for ...?"): find it
  with `./ownwing ext search <words>` and read it with `./ownwing ext info <id>` (description,
  licence, source, what it asks for; a Docker-socket app gets a plain warning). Once the person
  agrees, `./ownwing ext add <id> --yes` clones the listed commit into `extensions/<id>`, shows what
  it asks of the machine (tell them, as for any extension) and adds it; its required settings go in
  `.env`; then `./ownwing up`. "Update my apps": `./ownwing ext update --yes` after they've read what
  `ext update` (without `--yes`, in their terminal) would change; it stops on an app they edited
  (`--force` overwrites: ask first). Offline it uses the list it last fetched (`--refresh` to refetch).
- **Publish my app** to the Store: the app is a public git repository with an open-source LICENSE and
  its current Store listing in `store/` (make or refresh it first with `ownwing-store-listing`: the words,
  the categories, the feature graphic and the screenshots), committed and pushed. `./ownwing ext publish
  <folder>` checks both and opens a pull request with its entry (needs `gh auth login`; without it, it
  prints the entry and the manual steps); tell the person a maintainer reviews it. A new version: a new
  `whatsNew`, the listing made again, push, run it again.
- **Removing Photos**: `init --apps none`, then `./ownwing up` (its data stays).

## Invite

People are added in OwnWing, signed in as the owner: **OwnWing › People › Add a person**
(a name, a username, the kind of account, which apps). It gives an invite link to send them; they
choose a passcode and can add Face ID. Each person gets `<users>/<username>/` and their own
library. Say this; don't create accounts for them. Someone locked out:
`docker compose exec id ownwing-id recover <username>` prints a single-use link (72 hours).

## iPhone

Needs a Mac with Xcode, an Apple account and a domain the phone reaches (not `*.localhost`: on a
phone that's the phone). Walk through `docs/iphone.md`: `clients/ios/Config.xcconfig` from
`clients/ios/Config.example.xcconfig`, then `clients/ios/scripts/install-on-iphone.sh` from a Terminal on the Mac,
then trust the CA on the phone (`./ownwing ca`; on iOS also Certificate Trust Settings). On Linux,
say what they'll need on the Mac and stop there.

## Fix

1. `./ownwing doctor`, `./ownwing status`, then `./ownwing logs <service>` for what isn't healthy.
2. Match it in `docs/troubleshooting.md` (it covers ports, the people's folder, memory, Btrfs,
   names, certificates, lockouts, extensions, updates) and say the cause in a sentence.
3. Fix what's in the install (`.env`, a folder's owner, a stopped service), then `./ownwing up`.
   A change to OwnWing's own code is a different job: § Route the job in the skill.

Never delete data, rotate OwnWing's signing key or `down -v` to make an error go away.
