# Sourced by the dev scripts (from apps/files): this machine's settings. They come from the
# environment, else from the repo-root env file local/env/files.env (git-ignored: an install's own
# paths, addresses and ids), else each script's generic default. A variable already set wins.
#   load_env <file>     export each KEY=value of <file> that isn't set yet
load_env() {
  [ -f "$1" ] || return 0
  while IFS= read -r line || [ -n "$line" ]; do
    case "$line" in '' | '#'*) continue ;; esac
    key=${line%%=*}
    case "$key" in '' | [0-9]* | *[!A-Za-z0-9_]*) continue ;; esac
    eval "[ -n \"\${$key+x}\" ]" && continue
    val=${line#*=}
    case "$val" in \"*\") val=${val#\"}; val=${val%\"} ;; \'*\') val=${val#\'}; val=${val%\'} ;; esac
    export "$key=$val"
  done < "$1"
}

# local/env/files.env
LOCAL_ENV=${FILES_ENV_FILE:-../../local/env/files.env}
load_env "$LOCAL_ENV"
# where the dev builds and throwaway folders live (cargo caches, target, the dev server's run/)
FILES_DEV_HOME=${FILES_DEV_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/ownwing/files-dev}
# this user, so files made in the dev containers stay theirs
DEV_USER=${DEV_USER:-$(id -u):$(id -g)}
