#!/bin/sh
set -eu

image=mcr.microsoft.com/playwright:v1.63.0-noble
tool=$(cd "$(dirname "$0")" && pwd)
store=${SPAN_STORE:-/srv/data/STRATEGY_SPACE/span}
out=${SPAN_FETCH_OUT:-$store/nse}
uid=$(id -u)
session=$(XDG_RUNTIME_DIR="/run/user/$uid" systemctl --user show-environment)
display=$(printf '%s\n' "$session" | sed -n 's/^DISPLAY=//p')
xauthority=$(printf '%s\n' "$session" | sed -n 's/^XAUTHORITY=//p')

mode=fetch
cpus=2
memory=2g
if [ "${1:-}" = backfill ]; then
  mode=backfill
  shift
  cpus=4
  memory=4g
  dates=${SPAN_BACKFILL_DATES:?set SPAN_BACKFILL_DATES to the file of dates, one YYYY-MM-DD a line}
  incoming=${SPAN_BACKFILL_RAW:-$store/incoming}
fi

if [ -z "$display" ] || [ ! -r "$xauthority" ]; then
  echo "span-fetch: no desktop session on this machine's screen, so nothing was fetched" >&2
  exit 1
fi

first() { if [ -e "$1" ]; then printf '%s\n' "$1"; fi; }
card=$(first /dev/dri/card*)
render=$(first /dev/dri/renderD*)
if [ -z "$card" ] || [ -z "$render" ]; then
  echo "span-fetch: no graphics card in /dev/dri, so nothing was fetched" >&2
  exit 1
fi

in_browser() {
  exec docker run --rm --name ssp-span-fetch --init \
    --cpus "$cpus" --memory "$memory" --shm-size=1g \
    --user "$uid:$(id -g)" \
    --device /dev/dri \
    --group-add "$(stat -c %g "$card")" \
    --group-add "$(stat -c %g "$render")" \
    -e HOME=/tmp -e DISPLAY="$display" -e XAUTHORITY=/tmp/xauth \
    -v "$xauthority:/tmp/xauth:ro" \
    -v /tmp/.X11-unix:/tmp/.X11-unix \
    -v "$tool:/tool:ro" \
    -v "$out:/out" \
    -w /tool \
    "$@"
}

if [ "$mode" = backfill ]; then
  mkdir -p "$incoming"
  in_browser -e UV_THREADPOOL_SIZE=8 -v "$dates:/dates.txt:ro" -v "$incoming:/incoming" \
    "$image" node backfill.mjs --headed --dates-file /dates.txt --raw /incoming --out /out "$@"
fi
in_browser "$image" node fetch.mjs --headed --out /out "$@"
