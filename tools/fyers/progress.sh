#!/usr/bin/env bash
set -uo pipefail

host="${FYERS_SSH_HOST:-beonedge}"
port="${FYERS_PROGRESS_PORT:-45897}"
folder="${FYERS_VPS_FOLDER:-/srv/dev_stack/HISTORICAL_DATA}"
out="${FYERS_VPS_OUT:-/srv/data/DATA_DOWNLOADER/OHLC}"
address="http://localhost:${port}"
remote="cd ${folder} && exec nice -n 10 python3 -B -u -m tools.fyers.progress --listen ${port} --out ${out}"

open_page() {
  if command -v xdg-open >/dev/null 2>&1; then
    xdg-open "$1" >/dev/null 2>&1 &
  else
    printf 'Open this address in the browser: %s\n' "$1" >&2
  fi
}

relay() {
  while IFS= read -r line; do
    printf '%s\n' "$line"
    case "$line" in
      "Serving "*) open_page "$address" ;;
    esac
  done
}

echo "Type stop and press Enter to end."
exec {to_server}> >(ssh -L "${port}:127.0.0.1:${port}" -o ExitOnForwardFailure=yes "$host" "$remote" | relay)
server=$!

stop_wait_seconds=5

finish() {
  exec {to_server}>&-
  local waited=0
  while kill -0 "$server" 2>/dev/null && [ "$waited" -lt "$stop_wait_seconds" ]; do
    sleep 1
    waited=$((waited + 1))
  done
  if kill -0 "$server" 2>/dev/null; then
    echo "ssh was still up ${stop_wait_seconds} s after the server was told to stop (an open page keeps reconnecting); ending it."
    pkill -TERM -P "$server" 2>/dev/null
    wait "$server"
    exit "${1:-0}"
  fi
  wait "$server"
  local status=$?
  exit "${1:-$status}"
}
trap 'finish 130' INT
trap 'finish 143' TERM

while kill -0 "$server" 2>/dev/null; do
  if IFS= read -r -t 1 typed; then
    [ "$typed" = "stop" ] && break
  elif [ $? -le 128 ]; then
    break
  fi
done
finish
