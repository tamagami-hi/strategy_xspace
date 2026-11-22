#!/bin/sh
set -eu

image=mcr.microsoft.com/playwright:v1.63.0-noble
tool=$(cd "$(dirname "$0")" && pwd)
out=${SPAN_FETCH_OUT:-/srv/dev_stack/STRATEGY_SPACE/data/market/span/nse}
uid=$(id -u)
session=$(XDG_RUNTIME_DIR="/run/user/$uid" systemctl --user show-environment)
display=$(printf '%s\n' "$session" | sed -n 's/^DISPLAY=//p')
xauthority=$(printf '%s\n' "$session" | sed -n 's/^XAUTHORITY=//p')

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

exec docker run --rm --name ssp-span-fetch --init \
  --cpus 2 --memory 2g --shm-size=1g \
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
  "$image" node fetch.mjs --headed --out /out "$@"
