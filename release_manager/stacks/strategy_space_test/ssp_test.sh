#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# ─────────────────────────────────────────────────────────────────────────────
# ssp_test.sh — the test stack, compose project ssp_test on beonedge (DEP-10).
#
# Run it from the operator's machine. It copies itself, its server side
# (_ssp_test_up.sh for up, _ssp_test_ops.sh for the other commands), the compose
# file, the admin-table SQL and a copy of the live paths.json to the test folder
# on the server, then runs the same script there (--on-server) over SSH:
#
#   ssp_test.sh up VERSION         start on ssp-app:VERSION and ssp-worker:VERSION
#   ssp_test.sh seed-move VERSION  a stand-in for the live app data, to rehearse the move
#   ssp_test.sh down [--volumes]   stop it; --volumes also deletes its data
#   ssp_test.sh status             containers, version, health, registration, hold
#   ssp_test.sh logs [SERVICE]     the last 200 lines of postgres, app, worker or profile
#   ssp_test.sh load BUNDLE_DIR    ship an export's app and worker images, load them
#   ssp_test.sh admin-password     a new test admin password, kept on the server only
#   ssp_test.sh old-copies [--remove]
#                                  what a deploy would remove of the rehearsal's old
#                                  copies (DEP-13); --remove removes them
#   ssp_test.sh drive [--file F]... [--] ARGS
#                                  tools/teststack/driver.py ARGS inside ssp-test-worker
#
# Its market data folders sit under $ROOT/data_home, where the app mounts them
# as the live app mounts /srv/data/STRATEGY_SPACE's (DEP-12). Each up makes them,
# or moves them from $ROOT/rehearsal/app_data with the deploy's own code
# (_ssp_data_home.sh), and seed-move fills that folder from the test volume's
# market/ and registry/, so the move is rehearsed on the test's own data.
#
# The FYERS candle files (D73) are the test's own root, CANDLES_ROOT below, not
# the live paths.json's: read-only at /data/candles, never made by docker, and
# up refuses them while a folder or day file there is one the app's uid cannot
# read as other.
#
# What it never does: touch the live project strategy_space, its containers,
# volumes, .env or paths.json (the copy here is read for the archive and SPAN
# paths, the uid and the dump folder, and nothing writes it back; of the .env
# only the worker's two limits are read, DEP-11), write the candle files, copy
# market data off the server, listen beyond 127.0.0.1, or run sudo. Every docker
# command names the project ssp_test, an ssp-test-* container or an image tag.
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail

HOST="${SSP_TEST_HOST:-beonedge}"
ROOT=/srv/backup/STRATEGY_SPACE/test
PROJECT=ssp_test
COMPOSE_NAME=compose.ssp_test.yml
ENV_FILE="$ROOT/env/ssp_test.env"
PASSWORD_FILE="$ROOT/env/admin_password"
HEALTH_URL=http://127.0.0.1:47460/health
PORTS='( sport = :47460 or sport = :47462 )'
INIT_CONTAINER=ssp-test-app-init
DATA_HOME="$ROOT/data_home"
MOVE_FROM="$ROOT/rehearsal/app_data"
CANDLES_ROOT=/srv/data/DATA_DOWNLOADER/OHLC
LIMIT_KEYS=(SSP_WORKER_CPU_SECONDS SSP_WORKER_WALL_SECONDS)
ADMIN_TABLES=(brokerage_plans charge_rates market_sessions lot_sizes
              exchange_holidays risk_free_rates market_events settings)
HELD_TABLES=(market_event_spans full_weekend_sessions)
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

die() { printf 'ssp_test: %s\n' "$*" >&2; exit 1; }
warn() { printf 'ssp_test: %s\n' "$*" >&2; }
say() { printf '   %s\n' "$*"; }
ok() { say "$@"; }
info() { say "$@"; }
docker_bin() { printf 'docker\n'; }
usage() {
    sed -n '/^#   ssp_test.sh up/,/driver.py ARGS inside/p' "${BASH_SOURCE[0]}" | sed 's/^#//' >&2
    exit 2
}

# ── on the operator's machine ───────────────────────────────────────────────

on_server() {
    ssh -o BatchMode=yes "$HOST" "$(printf '%q ' "$ROOT/ssp_test.sh" --on-server "$@")"
}

# The profile goes in a folder of its own, which ssp-test-profile mounts: tar
# replaces a file with a new inode, so a mounted file would keep the old one.
# The old top-level copy, mounted by name before DEP-20, is removed.
sync_files() {
    tar -c --transform 's,^paths\.json$,live-paths.json,' \
        -C "$HERE" ssp_test.sh _ssp_test_up.sh _ssp_test_ops.sh "$COMPOSE_NAME" gate.jq pg_hba.conf \
        profile/profile.sql admin_tables_before.sql admin_tables_after.sql \
        -C "$HERE/../strategy_space" paths.json \
        -C "$HERE/../_shared" _ssp_data_home.sh \
        | ssh -o BatchMode=yes "$HOST" "mkdir -p -m 750 $ROOT && tar -x -C $ROOT \
            && chmod 755 $ROOT/profile && chmod 644 $ROOT/pg_hba.conf $ROOT/profile/profile.sql \
            && rm -f $ROOT/profile.sql"
}

# A bundle's tag may already name an image on the box, and the live stack may
# be running it. Loading another image under that tag would move the live tag,
# so a tag that exists is loaded only when it is the very same image.
local_load() {
    local bundle="${1:?usage: load BUNDLE_DIR}" manifest version key tag archive sha digest state
    manifest="$bundle/manifest.json"
    [[ -f "$manifest" ]] || die "no manifest.json in $bundle"
    version="$(jq -er .version "$manifest")"
    [[ "$version" =~ ^[0-9A-Za-z][0-9A-Za-z._-]*$ ]] || die "the bundle's version is not a plain tag: $version"
    (cd "$bundle" && sha256sum --quiet -c checksums.sha256) || die "$bundle fails its checksums"
    sync_files
    for key in app worker; do
        tag="$(jq -er --arg k "$key" '.images[$k].tag' "$manifest")"
        archive="$(jq -er --arg k "$key" '.images[$k].archive' "$manifest")"
        sha="$(jq -er --arg k "$key" '.images[$k].sha256' "$manifest")"
        digest="$(tar -xzOf "$bundle/$archive" index.json | jq -er '.manifests[0].digest')"
        state="$(on_server image-state "$tag" "$digest")" || die "could not ask $HOST about $tag"
        case "$state" in
            same) say "$tag is already loaded as ${digest:7:12}"; continue ;;
            absent) ;;
            *) die "$tag names another image on $HOST: refusing to move that tag" ;;
        esac
        say "shipping $archive ($(du -h "$bundle/$archive" | cut -f1)) to $ROOT/images/$version"
        ssh -o BatchMode=yes "$HOST" \
            "mkdir -p -m 750 $ROOT/images/$version && cat > $ROOT/images/$version/$key.tar.gz" \
            < "$bundle/$archive"
        on_server load-image "$tag" "$version/$key.tar.gz" "$sha" "$digest"
    done
    say "start it with: $0 up $version"
}

local_drive() {
    local driver_dir file
    driver_dir="$(cd "$HERE/../../../tools/teststack" && pwd)"
    local parts=(-C "$driver_dir" driver.py)
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --file)
                file="${2:?--file needs a path}"
                [[ -f "$file" ]] || die "no file $file"
                parts+=(-C "$(cd "$(dirname "$file")" && pwd)" "$(basename "$file")")
                shift 2 ;;
            --) shift; break ;;
            *) break ;;
        esac
    done
    sync_files
    tar -c "${parts[@]}" | on_server drive "$@"
}

local_main() {
    local command="${1:-}"
    [[ $# -gt 0 ]] && shift
    case "$command" in
        up|seed-move) [[ $# -eq 1 ]] || usage; sync_files; on_server "$command" "$1" ;;
        down|status|logs|admin-password|old-copies) sync_files; on_server "$command" "$@" ;;
        load) [[ $# -eq 1 ]] || usage; local_load "$1" ;;
        drive) local_drive "$@" ;;
        *) usage ;;
    esac
}

# ── on the server ───────────────────────────────────────────────────────────
#
# The server side is _ssp_test_up.sh and _ssp_test_ops.sh, sourced here.

server_main() {
    local command="${1:-}"
    [[ $# -gt 0 ]] && shift
    # shellcheck source=../_shared/_ssp_data_home.sh
    source "$HERE/_ssp_data_home.sh"
    # shellcheck source=_ssp_test_up.sh
    source "$HERE/_ssp_test_up.sh"
    # shellcheck source=_ssp_test_ops.sh
    source "$HERE/_ssp_test_ops.sh"
    declare -gA P=()
    live_paths
    case "$command" in
        up) server_up "$@" ;;
        seed-move) server_seed_move "$@" ;;
        down) server_down "$@" ;;
        status) server_status ;;
        logs) compose logs --no-color --tail 200 "$@" ;;
        admin-password) server_admin_password ;;
        old-copies) server_old_copies "$@" ;;
        drive) server_drive "$@" ;;
        image-state) server_image_state "$@" ;;
        load-image) server_load_image "$@" ;;
        *) die "unknown command on the server: $command" ;;
    esac
}

if [[ "${1:-}" == --on-server ]]; then
    shift
    server_main "$@"
else
    local_main "$@"
fi
