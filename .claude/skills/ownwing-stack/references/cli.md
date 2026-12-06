# The `./ownwing` CLI

Read when changing the script. Commands: init, up, down, status, logs, update, backup, restore, ca,
setup-link, doctor, ext add/list/remove/check (`./ownwing --help`).

- **Bash 3.2-safe** (macOS's): no associative arrays, no `${x,,}`, no `mapfile`. `bash -n ownwing`
  runs in the `stack` check.
- Helpers at the top: `say good warn die`, `env_get`/`env_set` (edit `.env` in place), `load`
  (reads `.env`), `dc` (`docker compose`), `need_jq`, `has_profile`, `host_of`/`url_of`.
- `sync_env` writes the managed values (`COMPOSE_FILE`, `OWNWING_URL_PORT`, `OWNWING_APPS`,
  `OWNWING_APP_FOLDERS` from the added extensions' `storage` blocks).
- Per service: `make_dirs`, `make_secrets`, `print_urls`, `cmd_backup`/`cmd_restore`,
  `help_init`/`cmd_help`.
- `ext` lives in `ext_add`/`ext_remove`/`ext_list`/`ext_check` + `manifest_problems` (keep it in
  step with `extensions/schema/ownwing-extension.schema.json`), `write_ext_file`
  (`compose.extensions.yaml`) and `write_ext_sites` (`data/caddy/sites/ext-<id>.caddy`); `cmd_up`
  rewrites both on every run. `cmd_backup`/`cmd_restore` run each added extension's manifest
  `backup` (its dump to `extensions/<id>.dump.gz`, its `skip` folders left out of
  `extensions.tar.gz`); a manifest field is read generically, never per extension.
