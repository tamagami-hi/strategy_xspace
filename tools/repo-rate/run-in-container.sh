#!/bin/sh
set -eu

image=mcr.microsoft.com/playwright:v1.63.0-noble
tool=$(cd "$(dirname "$0")" && pwd)
out=${REPO_RATE_OUT:-/srv/data/STRATEGY_SPACE/rates/repo}

mkdir -p "$out"
exec docker run --rm --name ssp-repo-rate --init \
  --cpus 1 --memory 1g --shm-size=512m \
  --user "$(id -u):$(id -g)" \
  -e HOME=/tmp \
  -v "$tool:/tool:ro" \
  -v "$out:/out" \
  -w /tool \
  "$image" node fetch.mjs --out /out "$@"
