# Sourced by dev-sim.sh (the iPhone simulator): the variables a Debug build reads at launch for one route, so
# every screenshot draws the same screens on the same data. `dev_env <route>` fills DEV_ENV with
# NAME=value pairs: OwnWing's sample answers (packages/contracts/auth), the adaptive UI's examples, the route and the
# module it opens, every OWNWING_DEV_* set in the caller's environment, and for the hub routes the shared Home data
# (Alice Martin, Monday 2026-12-07 09:00 UTC, every app ready, OwnWing's six then Pomodoro with its mark;
# OWNWING_DEV_NOW and OWNWING_DEV_TZ change the moment). Run from clients/ios.

# the adaptive UI's examples as one JSON object, for the ui/<example> routes (a fake extension serves them)
ui_examples() {
  local out="{" first=1 f
  for f in ../../packages/contracts/ui/examples/*.json; do
    [ $first = 1 ] || out+=","
    first=0
    out+="\"$(basename "$f" .json)\":$(tr -d '\n' < "$f")"
  done
  echo "$out}"
}

home_apps() {
  local a='' id name
  for id in photos:Photos files:Files notes:Notes calendar:Calendar reminders:Reminders contacts:Contacts; do
    name=${id#*:}; id=${id%%:*}
    a+="{\"id\":\"$id\",\"name\":\"$name\",\"url\":\"https://$id.example.com\",\"core\":true},"
  done
  echo "{\"apps\":[$a{\"id\":\"pomodoro\",\"name\":\"Pomodoro\",\"url\":\"https://pomodoro.example.com\",\"color\":\"#EE5596\",\"core\":false,\"languages\":[\"fr\",\"pt-BR\"],\"mark\":\"file://$(cd ../../packages/contracts/auth && pwd)/pomodoro-mark.png\"}]}"
}

dev_env() {
  local r=$1 v c
  DEV_ENV=()
  # every OWNWING_DEV_* set here reaches the app (a module's dev server, an extension's own variables)
  for v in $(compgen -v | grep '^OWNWING_DEV_' || true); do DEV_ENV+=("$v=${!v}"); done
  # the listing/<n> routes: an extension's recorded answers (tools/scripts/app-listing/), by the path of the file mac.sh copied (with
  # its pictures it is too long for a variable)
  if [ -n "${OWNWING_DEV_RECORDING_FILE:-}" ]; then DEV_ENV+=("OWNWING_DEV_RECORDING=$(cd "$(dirname "$OWNWING_DEV_RECORDING_FILE")" && pwd)/$(basename "$OWNWING_DEV_RECORDING_FILE")"); fi
  local contract=../../packages/contracts/auth
  for c in ACCOUNT:account PEOPLE:people CATALOG:catalog ACTIVITY:activity GROUPS:groups SSO:applications TOTP:totp \
    APPS:apps APP_PASSWORDS:app-passwords AGENTS:agents STORAGE:storage ERASE:erase HUB:hub SEARCH:search; do
    v=OWNWING_DEV_${c%%:*}
    [ -n "${!v:-}" ] && continue # one set by hand stays (an install with no Today: OWNWING_DEV_HUB)
    DEV_ENV+=("$v=$(tr -d '\n' < "$contract/${c#*:}.json")")
  done
  # OwnWing's notifications (packages/contracts/notifications): the list and Settings › Notifications
  DEV_ENV+=("OWNWING_DEV_NOTIFICATIONS=$(tr -d '\n' < ../../packages/contracts/notifications/list.json)"
    "OWNWING_DEV_NOTIFICATION_SETTINGS=$(tr -d '\n' < ../../packages/contracts/notifications/settings.json)")
  DEV_ENV+=("OWNWING_DEV_UI=$(ui_examples)" "OWNWING_DEV_OPEN=${r%%/*}" "OWNWING_DEV_ROUTE=$r")
  case "$r" in
    # Home's data for the hub, the notifications' and Settings › Notifications' routes too
    hub|hub/*|notifications|notifications/*|settings/notifications|settings/health|settings/health/ask) DEV_ENV+=(OWNWING_DEV_HOME=1 "TZ=${OWNWING_DEV_TZ:-UTC}"
      "OWNWING_DEV_NOW=${OWNWING_DEV_NOW:-2026-12-07T09:00:00Z}"
      'OWNWING_DEV_PERSON={"sub":"owner","username":"alice","name":"Alice Martin","kind":"admin"}'
      "OWNWING_DEV_APPS=$(home_apps)") ;;
  esac
}
