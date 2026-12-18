#!/usr/bin/env bash
set -uo pipefail

host="${FYERS_SSH_HOST:-beonedge}"
port="${FYERS_LOGIN_PORT:-45896}"
folder="${FYERS_VPS_FOLDER:-/srv/dev_stack/HISTORICAL_DATA}"
limit_seconds=330
address_prefix="https://api-t1.fyers.in/api/v3/generate-authcode"
remote="bash -lc 'cd ${folder} && python3 -u -m tools.fyers login --listen ${port} && bash tools/fyers/after-login.sh start'"

open_address() {
  if command -v xdg-open >/dev/null 2>&1; then
    xdg-open "$1" >/dev/null 2>&1 &
  else
    printf 'Open this address in the browser: %s\n' "$1" >&2
  fi
}

timeout "$limit_seconds" ssh -L "${port}:127.0.0.1:${port}" -o ExitOnForwardFailure=yes "$host" "$remote" |
  while IFS= read -r line; do
    printf '%s\n' "$line"
    case "$line" in
      "$address_prefix"*) open_address "$line" ;;
    esac
  done
exit "${PIPESTATUS[0]}"
