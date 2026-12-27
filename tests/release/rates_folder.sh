#!/usr/bin/env bash
# The repo-rate tool's folder (D76, ENG-8): read-only at /data/rates in the app
# alone, live and test, with SSP_RATES_DIR naming it; paths.json keeps it apart
# from every other data folder; a deploy or a reload refuses a missing one, a
# rollback never does; and the test stack's up and gate ask the same.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED="$ROOT/release_manager/stacks/_shared"
STACK="$ROOT/release_manager/stacks/strategy_space"
TEST_STACK="$ROOT/release_manager/stacks/strategy_space_test"
WORK="$(mktemp -d)"
trap 'chmod -R u+rwx "$WORK"; rm -rf "$WORK"' EXIT
FAILED=0

check() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

holds() {
    if [[ "$2" == *"$3"* ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected to hold: %s\n      found: %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

status_of() { sed -n 's/^status //p' <<<"$1"; }

# ── the contract ────────────────────────────────────────────────────────────

validate() {
    RM_DIR="$ROOT/release_manager" bash -c '
        source "$RM_DIR/lib/paths.sh"
        paths_validate strategy_space "$1"
    ' _ "$1" 2>&1
    printf 'status %s\n' "$?"
}
with() { jq "$1" "$STACK/paths.json" > "$WORK/paths.json"; validate "$WORK/paths.json"; }

check "the live contract validates" "$(validate "$STACK/paths.json")" "status 0"
check "it names the tool's folder" "$(jq -r .data.rates_root "$STACK/paths.json")" /srv/data/STRATEGY_SPACE/rates/repo
found="$(with 'del(.data.rates_root)')"
check "a contract without it is refused" "$(status_of "$found")" 1
found="$(with '.data.rates_root = "rates/repo"')"
check "a relative folder is refused" "$(status_of "$found")" 1
found="$(with '.data.rates_root = "/srv/data/STRATEGY SPACE/rates"')"
check "a folder with a space is refused" "$(status_of "$found")" 1
for key in archive_root span_root cache_root app_data market_root registry_root lots_root; do
    found="$(with ".data.rates_root = .data.$key + \"/rates\"")"
    check "a folder inside $key is refused" "$(status_of "$found")" 1
    holds "and named" "$found" "data.rates_root"
    found="$(with ".data.$key = .data.rates_root + \"/inner\"")"
    check "$key inside the folder is refused" "$(status_of "$found")" 1
done
found="$(with '.data.rates_root = .data.span_root')"
check "the folder in the SPAN folder's place is refused" "$(status_of "$found")" 1
found="$(with '.data.rates_root = .vps.stack_dir + "/rates"')"
check "a folder inside the stack directory is refused" "$(status_of "$found")" 1

# ── the release scripts ─────────────────────────────────────────────────────

# a fresh stack: the archive, the cache and the app data exist, the rates
# folder does not, and the compose file is the one of this release.
fresh() {
    rm -rf "$WORK/stack"
    mkdir -p "$WORK/stack/archive" "$WORK/stack/cache" "$WORK/stack/data"
    cp "$STACK/compose.strategy_space.yml" "$WORK/stack/compose.yml"
    grep -v RATES "$WORK/stack/compose.yml" > "$WORK/stack/before.yml"
}

run() {
    bash -c '
        set -euo pipefail
        source "$1/_ssp_lib.sh"
        P=([data_archive]="$2/archive" [data_span]="$2/span" [data_rates]="$2/rates"
           [data_cache]="$2/cache" [data_app]="$2/data" [data_uid]="$(id -u)"
           [compose_file]="$2/compose.yml" [docker]="$2/docker" [image_prefix]=ssp)
        shift 2
        "$@"
    ' _ "$SHARED" "$WORK/stack" "$@" 2>&1
    printf 'status %s\n' "$?"
}

fresh
found="$(run ssp_assert_data_mounts)"
check "the mounts a rollback asserts do not name the rates folder" "$(status_of "$found")" 0
found="$(run ssp_assert_rates_folder)"
check "a deploy that mounts the rates folder refuses a missing one" "$(status_of "$found")" 1
holds "and says how to make it" "$found" "mkdir -p $WORK/stack/rates"
mkdir "$WORK/stack/rates"
found="$(run ssp_assert_rates_folder)"
check "a deploy accepts the folder once it exists" "$(status_of "$found")" 0

fresh
cp "$WORK/stack/before.yml" "$WORK/stack/compose.yml"
found="$(run ssp_assert_rates_folder)"
check "a reload of a release that mounts no rates folder asks for none" "$(status_of "$found")" 0

fresh
found="$(run ssp_warn_rates_folder "$WORK/stack/before.yml")"
check "a rollback to a release that mounts none says nothing" "$found" "status 0"
found="$(run ssp_warn_rates_folder "$WORK/stack/compose.yml")"
check "a rollback to one that mounts it is not refused" "$(status_of "$found")" 0
holds "but says the folder is missing" "$found" "rates folder missing"
found="$(run ssp_warn_rates_folder "$WORK/stack/no-such-archive.yml")"
check "a rollback archive with no compose file is not refused either" "$(status_of "$found")" 0

calls() { grep -c "$2" "$SHARED/$1" || true; }
check "the rollback never asserts the rates folder" "$(calls _ssp_rollback.sh ssp_assert_rates_folder)" 0
check "the rollback warns of it" "$(calls _ssp_rollback.sh ssp_warn_rates_folder)" 1
check "the deploy and the reload assert it" "$(calls _ssp_deploy.sh ssp_assert_rates_folder)" 2

docker_env() {
    printf '#!/usr/bin/env bash\nenv | grep "^SSP_" > "%s/stack/docker.env"\n' "$WORK" > "$WORK/stack/docker"
    chmod +x "$WORK/stack/docker"
}
fresh
docker_env
found="$(bash -c '
    set -euo pipefail
    source "$1/_ssp_lib.sh"
    P=([data_archive]=/a [data_span]=/s [data_rates]="$2/rates" [data_cache]=/c [data_app]=/d
       [data_market]=/m [data_registry]=/r [data_lots]=/l [data_uid]=10001 [stack_dir]="$2"
       [docker]="$2/docker" [compose_project]=strategy_space [compose_file]="$2/compose.yml")
    ssp_use_version 1.2.3
    compose config
' _ "$SHARED" "$WORK/stack" 2>&1; printf 'status %s\n' "$?")"
check "compose runs" "$(status_of "$found")" 0
holds "compose is given the rates folder" "$(cat "$WORK/stack/docker.env")" "SSP_RATES_ROOT=$WORK/stack/rates"

# ── the compose files ───────────────────────────────────────────────────────

live_service() { awk -v s="  $2:" '$0 == s {p=1; next} /^  [a-z]+:$/ {p=0} p' "$1"; }
live_app="$(live_service "$STACK/compose.strategy_space.yml" app)"
holds "live: the app mounts the folder read-only at /data/rates" "$live_app" \
    '${SSP_RATES_ROOT:?SSP_RATES_ROOT must be set by the deploy script}:/data/rates:ro'
holds "live: the app reads it as SSP_RATES_DIR" "$live_app" "SSP_RATES_DIR: /data/rates"
check "live: no other service mounts or names it" \
    "$(grep -c 'RATES' "$STACK/compose.strategy_space.yml")" "$(grep -c 'RATES' <<<"$live_app")"

mkdir -p "$WORK/archive" "$WORK/span" "$WORK/rates" "$WORK/ohlc" \
    "$WORK/home/market" "$WORK/home/registry" "$WORK/home/lots"
SSP_VERSION=1.2.3 SSP_UID=10001 SSP_ARCHIVE_ROOT="$WORK/archive" SSP_SPAN_ROOT="$WORK/span" \
    SSP_RECORDER_ROOT="$WORK/recorder" SSP_RATES_ROOT="$WORK/rates" SSP_MARKET_ROOT="$WORK/home/market" \
    SSP_REGISTRY_ROOT="$WORK/home/registry" SSP_LOTS_ROOT="$WORK/home/lots" SSP_CANDLES_ROOT="$WORK/ohlc" \
    docker compose -p ssp_test -f "$TEST_STACK/compose.ssp_test.yml" config --format json \
    > "$WORK/config.json" 2> "$WORK/config.err"
check "test: compose reads the file" "$?" 0

rates="$(jq -c '[.services.app.volumes[]? | select(.target == "/data/rates")]' "$WORK/config.json")"
check "test: the app mounts the folder once" "$(jq length <<<"$rates")" 1
check "test: from SSP_RATES_ROOT" "$(jq -r '.[0].source' <<<"$rates")" "$WORK/rates"
check "test: as a bind" "$(jq -r '.[0].type' <<<"$rates")" bind
check "test: read-only" "$(jq -r '.[0].read_only' <<<"$rates")" true
check "test: never made by docker" "$(jq -r '.[0].bind.create_host_path // false' <<<"$rates")" false
check "test: the app reads it as SSP_RATES_DIR" \
    "$(jq -r '.services.app.environment.SSP_RATES_DIR' "$WORK/config.json")" /data/rates
check "test: no other service mounts it" \
    "$(jq '[.services | to_entries[] | select(.key != "app") | .value.volumes[]? | select(.source == $r)] | length' \
        --arg r "$WORK/rates" "$WORK/config.json")" 0
check "test: the compose file refuses to start without it" \
    "$(grep -c 'SSP_RATES_ROOT:?' "$TEST_STACK/compose.ssp_test.yml")" 1

BEONEDGE_CORES=8
BEONEDGE_MEMORY=$((14917 * 1048576))
gated() {
    bash -c '
        set -euo pipefail
        die() { printf "ssp_test: %s\n" "$*" >&2; exit 1; }
        say() { printf "   %s\n" "$*"; }
        source "$1/_ssp_test_up.sh"
        ROOT="$1" COMPOSE_NAME=compose.ssp_test.yml
        SSP_ARCHIVE_ROOT="$3/archive" SSP_SPAN_ROOT="$3/span" SSP_CANDLES_ROOT="$3/ohlc"
        SSP_RECORDER_ROOT="$3/recorder" SSP_RATES_ROOT="$3/rates"
        SSP_MARKET_ROOT="$3/home/market" SSP_REGISTRY_ROOT="$3/home/registry" SSP_LOTS_ROOT="$3/home/lots"
        SSP_GATE_NPROC="$4" SSP_GATE_MEM_BYTES="$5" CONFIG="$2"
        compose() { cat "$CONFIG"; }
        gate
    ' _ "$TEST_STACK" "$1" "$WORK" "$BEONEDGE_CORES" "$BEONEDGE_MEMORY" 2>&1
    printf 'status %s\n' "$?"
}
altered() {
    jq "$1" --arg w "$WORK" "$WORK/config.json" > "$WORK/altered.json"
    gated "$WORK/altered.json"
}
mount='(.services.app.volumes[] | select(.target == "/data/rates"))'

check "test: the gate passes the file as it is" "$(gated "$WORK/config.json")" "status 0"
found="$(altered "$mount.read_only = false")"
check "test: the gate refuses a writable rates mount" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/rates"
found="$(altered "$mount.source = \$w + \"/archive\"")"
check "test: and another folder in its place" "$(status_of "$found")" 1
found="$(altered "$mount.bind.create_host_path = true")"
check "test: and one docker may make" "$(status_of "$found")" 1
found="$(altered ".services.worker.volumes += [{type: \"bind\", source: (\$w + \"/rates\"), target: \"/data/rates\", read_only: true}]")"
check "test: and the worker mounting it" "$(status_of "$found")" 1

check "test: live_paths reads the folder from the live contract" \
    "$(grep -c 'SSP_RATES_ROOT="$(jq -er .data.rates_root "$contract")"' "$TEST_STACK/_ssp_test_up.sh")" 1

up_check() {
    bash -c '
        set -euo pipefail
        die() { printf "ssp_test: %s\n" "$*" >&2; exit 1; }
        say() { printf "   %s\n" "$*"; }
        source "$1/_ssp_test_up.sh"
        check_rates_folder "$2"
    ' _ "$TEST_STACK" "$1" 2>&1
    printf 'status %s\n' "$?"
}
found="$(up_check "$WORK/no-rates")"
check "test: up refuses a missing folder" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/no-rates"
check "test: and passes one that exists" "$(status_of "$(up_check "$WORK/rates")")" 0
before_gate="$(awk '/^server_up\(\)/{s=1} s && /check_rates_folder "\$SSP_RATES_ROOT"/{c=NR} s && /^    compose up -d$/{u=NR} END{print (c && u && c < u) ? "before" : "after"}' "$TEST_STACK/_ssp_test_up.sh")"
check "test: up asks before it starts the app" "$before_gate" before

# ── the environment examples ────────────────────────────────────────────────

for file in "$ROOT/config/env.example" "$STACK/.env.example"; do
    check "$(basename "$file") declares SSP_RATES_DIR" "$(grep -c '^SSP_RATES_DIR=$' "$file")" 1
done

exit "$FAILED"
