#!/usr/bin/env bash
# tickvault's running day (PRJ-31): two folders by name, read-only, in the app
# alone, live and test; never their parent, never made by docker or a script; a
# deploy, a reload and the test's up refuse a missing one by name; and the test
# stack's gate lets nothing else of that tree in.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED="$ROOT/release_manager/stacks/_shared"
STACK="$ROOT/release_manager/stacks/strategy_space"
TEST_STACK="$ROOT/release_manager/stacks/strategy_space_test"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
FAILED=0

check() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}
status_of() { sed -n 's/^status //p' <<<"$1"; }

validate() {
    RM_DIR="$ROOT/release_manager" bash -c '
        source "$RM_DIR/lib/paths.sh"
        paths_validate strategy_space "$1"
    ' _ "$1" 2>&1
    printf 'status %s\n' "$?"
}
with() { jq "$1" "$STACK/paths.json" > "$WORK/paths.json"; validate "$WORK/paths.json"; }

check "the live contract validates" "$(validate "$STACK/paths.json")" "status 0"
check "it names tickvault's running folder" "$(jq -r .data.recorder_root "$STACK/paths.json")" \
    /srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA
check "a contract without it is refused" "$(status_of "$(with 'del(.data.recorder_root)')")" 1
for key in cache_root app_data market_root registry_root lots_root; do
    check "a folder inside $key is refused" "$(status_of "$(with ".data.recorder_root = .data.$key + \"/running\"")")" 1
done

FOLDERS=(INDICES _instruments)
UNREAD=(_state INDICES_FnO)
mkdir -p "$WORK/recorder/INDICES_FnO" "$WORK/archive" "$WORK/span" "$WORK/rates" "$WORK/ohlc" "$WORK/cache" "$WORK/data" "$WORK/home/market" \
    "$WORK/home/registry" "$WORK/home/lots" "$WORK/recorder/_state"
for folder in "${FOLDERS[@]}"; do mkdir "$WORK/recorder/$folder"; done
rendered() {
    SSP_VERSION=1.2.3 SSP_UID=10001 SSP_ARCHIVE_ROOT="$WORK/archive" SSP_SPAN_ROOT="$WORK/span" \
        SSP_RATES_ROOT="$WORK/rates" SSP_CACHE_ROOT="$WORK/cache" SSP_APP_DATA_ROOT="$WORK/data" \
        SSP_MARKET_ROOT="$WORK/home/market" SSP_REGISTRY_ROOT="$WORK/home/registry" \
        SSP_LOTS_ROOT="$WORK/home/lots" SSP_CANDLES_ROOT="$WORK/ohlc" SSP_RECORDER_ROOT="$WORK/recorder" \
        docker compose -p "$1" -f "$2" config --format json 2> "$WORK/config.err"
}
expected="$(jq -nc --arg r "$WORK/recorder" '[
    [$r + "/INDICES", "/data/running/INDICES", "bind", true, false],
    [$r + "/_instruments", "/data/instruments", "bind", true, false]]')"
mounted='[.services.app.volumes[] | select(.source // "" | startswith($r))
    | [.source, .target, .type, .read_only // false, .bind.create_host_path // false]] | sort'
others='[.services | to_entries[] | select(.key != "app") | .value.volumes[]?
    | select(.source // "" | startswith($r))] | length'
rendered strategy_space "$STACK/compose.strategy_space.yml" > "$WORK/live.json"
check "live: compose reads the file" "$?" 0
rendered ssp_test "$TEST_STACK/compose.ssp_test.yml" > "$WORK/test.json"
check "test: compose reads the file" "$?" 0
for stack in live test; do
    config="$WORK/$stack.json"
    check "$stack: the app mounts the two folders, read-only and never made" \
        "$(jq -c --arg r "$WORK/recorder" "$mounted" "$config")" "$expected"
    check "$stack: the app alone, which holds the token, has a limit on core files" \
        "$(jq -c '[.services | to_entries[] | select(.value.ulimits | has("core")) | .key]' "$config" 2>/dev/null)" '["app"]'
    check "$stack: no other service mounts any of them" "$(jq --arg r "$WORK/recorder" "$others" "$config")" 0
    check "$stack: the app reads the running files there" \
        "$(jq -r '.services.app.environment.SSP_RUNNING_DIR' "$config")" /data/running
    check "$stack: and the instrument lists there" \
        "$(jq -r '.services.app.environment.SSP_INSTRUMENTS_DIR' "$config")" /data/instruments
    names="$(jq -r '[.services[] | .environment // {} | keys[] | select(startswith("SSP_LIVE_"))] | sort | join(" ")' "$config")"
    check "$stack: the six names go to one service" "$names" \
        "SSP_LIVE_KITE_API_KEY SSP_LIVE_KITE_USER_ID SSP_LIVE_TOKEN_CF_CLIENT_ID SSP_LIVE_TOKEN_CF_CLIENT_SECRET SSP_LIVE_TOKEN_TOTP_SEED SSP_LIVE_TOKEN_URL"
done

# compose prints a limit of 0 as {}, so the 0 is read in the files themselves.
for file in "$STACK/compose.strategy_space.yml" "$TEST_STACK/compose.ssp_test.yml"; do
    check "$(basename "$file"): the limit is 0" "$(grep -A1 '^    ulimits:$' "$file" | tail -1)" "      core: 0"
done

gated() {
    bash -c '
        set -euo pipefail
        die() { printf "ssp_test: %s\n" "$*" >&2; exit 1; }
        say() { :; }
        source "$1/_ssp_test_up.sh"
        ROOT="$1" COMPOSE_NAME=compose.ssp_test.yml
        SSP_ARCHIVE_ROOT="$3/archive" SSP_SPAN_ROOT="$3/span" SSP_CANDLES_ROOT="$3/ohlc" SSP_RATES_ROOT="$3/rates"
        SSP_MARKET_ROOT="$3/home/market" SSP_REGISTRY_ROOT="$3/home/registry" SSP_LOTS_ROOT="$3/home/lots"
        SSP_RECORDER_ROOT="$3/recorder" SSP_GATE_NPROC=8 SSP_GATE_MEM_BYTES=$((14917 * 1048576)) CONFIG="$2"
        compose() { cat "$CONFIG"; }
        gate
    ' _ "$TEST_STACK" "$1" "$WORK" 2>&1
    printf 'status %s\n' "$?"
}
altered() { jq "$1" --arg r "$WORK/recorder" "$WORK/test.json" > "$WORK/altered.json"; gated "$WORK/altered.json"; }
one='.services.app.volumes |= map(if .target == "/data/running/INDICES" then'
check "the gate lets the two in" "$(gated "$WORK/test.json")" "status 0"
check "the gate refuses the folder over them" "$(status_of "$(altered "$one .source = \$r else . end)")")" 1
for folder in "${UNREAD[@]}"; do
    check "the gate refuses $folder" "$(status_of "$(altered "$one .source = \$r + \"/$folder\" else . end)")")" 1
done
check "the gate refuses a writable one" "$(status_of "$(altered "$one .read_only = false else . end)")")" 1
check "the gate refuses one that docker may make" \
    "$(status_of "$(altered "$one .bind.create_host_path = true else . end)")")" 1
check "the gate refuses one of them in the worker" "$(status_of "$(altered '.services.app.volumes as $v
    | .services.worker.volumes += [$v[] | select(.target == "/data/running/INDICES")]')")" 1

asserted() {
    bash -c '
        set -euo pipefail
        source "$1/_ssp_lib.sh"
        P=([data_recorder]="$2" [compose_file]="$3")
        ssp_assert_recorder_folders
    ' _ "$SHARED" "$1" "$2" 2>&1
    printf 'status %s\n' "$?"
}
upped() {
    bash -c '
        set -euo pipefail
        die() { printf "ssp_test: %s\n" "$*" >&2; exit 1; }
        say() { :; }
        source "$1/_ssp_test_up.sh"
        check_recorder_folders "$2"
    ' _ "$TEST_STACK" "$1" 2>&1
    printf 'status %s\n' "$?"
}
compose="$STACK/compose.strategy_space.yml"
grep -v RECORDER "$compose" > "$WORK/before.yml"
check "a deploy finds the two" "$(status_of "$(asserted "$WORK/recorder" "$compose")")" 0
check "up finds the two" "$(status_of "$(upped "$WORK/recorder")")" 0
for folder in "${FOLDERS[@]}"; do
    rmdir "$WORK/recorder/$folder"
    found="$(asserted "$WORK/recorder" "$compose")"
    check "a deploy without $folder is refused" "$(status_of "$found")" 1
    check "and names it" "$(grep -c "recorder/$folder" <<<"$found")" 1
    check "up without $folder is refused" "$(status_of "$(upped "$WORK/recorder")")" 1
    check "a release that mounts none asks for none" "$(asserted "$WORK/recorder" "$WORK/before.yml")" "status 0"
    mkdir "$WORK/recorder/$folder"
done
check "the deploy and the reload ask for them" \
    "$(grep -c ssp_assert_recorder_folders "$SHARED/_ssp_deploy.sh")" 2

exit "$FAILED"
