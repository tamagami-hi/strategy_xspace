#!/usr/bin/env bash
set -euo pipefail

host="${FYERS_SSH_HOST:-beonedge}"
folder="${FYERS_VPS_FOLDER:-/srv/dev_stack/HISTORICAL_DATA}"
ref="${1:-main}"
repo="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
code="tools/fyers"
there="cd '${folder}'"
unpack="mkdir -p '${folder}' && tar -x -C '${folder}' -f -"
hashes="${there} && find '${code}' -type f ! -path '*/__pycache__/*' -print0 | sort -z | xargs -0 -r sha256sum"
smoke="${there} && python3 --version && python3 -B -m tools.fyers plan --dry-run"

listing_here() {
  git -C "$repo" ls-tree -r --name-only "$ref" "$code" | while IFS= read -r path; do
    printf '%s  %s\n' "$(git -C "$repo" show "$ref:$path" | sha256sum | cut -d' ' -f1)" "$path"
  done | sort -k2
}

listing_there() {
  ssh "$host" "$hashes" | sort -k2
}

dropped() {
  comm -13 <(listing_here | cut -d' ' -f3- | sort) <(listing_there | cut -d' ' -f3- | sort) |
    grep -E '^tools/fyers/[A-Za-z0-9_./-]+[.](py|sh)$' || true
}

echo "Copying $code at $ref ($(git -C "$repo" rev-parse --short "$ref")) to $host:$folder"
git -C "$repo" archive --format=tar "$ref" "$code" | ssh "$host" "$unpack"

mapfile -t gone < <(dropped)
if [ "${#gone[@]}" -gt 0 ]; then
  echo "Removing code $ref no longer has: ${gone[*]}"
  remove="${there} && rm -f --$(printf " '%s'" "${gone[@]}")"
  ssh "$host" "$remove"
fi

if ! diff <(listing_here) <(listing_there); then
  echo "The copy on $host differs from $ref's $code (lines above); nothing was removed there." >&2
  exit 1
fi
echo "The copy equals $ref's $code, file for file."

ssh "$host" "$smoke"
