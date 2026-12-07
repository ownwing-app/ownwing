# Sourced by the dev scripts (from apps/photos): this machine's settings. They come from the
# environment, else from the repo-root env file local/env/photos.env (git-ignored: an install's own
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

# local/env/photos.env
LOCAL_ENV=${PHOTOS_ENV_FILE:-../../local/env/photos.env}
load_env "$LOCAL_ENV"
# where the dev builds and test folders live (cargo caches, target, test data)
PHOTOS_DEV_HOME=${PHOTOS_DEV_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/ownwing/photos-dev}
# the throwaway test libraries (scripts/make-test-library.sh); on the same filesystem as the real
# library for reflinked copies
PHOTOS_TEST_ROOT=${PHOTOS_TEST_ROOT:-$PHOTOS_DEV_HOME/test}
# this user, so files made in the dev containers stay theirs
DEV_USER=${DEV_USER:-$(id -u):$(id -g)}
# the Intel GPU when there is one: the device and its group
GPU_ARGS=""
if [ -e /dev/dri/renderD128 ]; then
  GPU_ARGS="--device /dev/dri --group-add $(stat -c %g /dev/dri/renderD128)"
fi
