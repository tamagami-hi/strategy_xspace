#!/usr/bin/env bash
# The live stack's candle files (E2 T4, the feed since E29 T1): paths.json names
# the FYERS OHLC root, the app and the feed alone each bind it once, read-only at
# /data/candles, never made by docker, with SSP_CANDLES_DIR naming it; a deploy or a reload refuses a missing, unreadable
# or wrongly mounted root and a rollback never checks it; the readiness check
# reports it; and DEP-6's caps and every other setting stay as they were.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED="$ROOT/release_manager/stacks/_shared"
STACK="$ROOT/release_manager/stacks/strategy_space"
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
check "it names the FYERS OHLC root" "$(jq -r .data.candles_root "$STACK/paths.json")" /srv/data/DATA_DOWNLOADER/OHLC
found="$(with '.data.candles_root = "DATA_DOWNLOADER/OHLC"')"
check "a relative root is refused" "$(status_of "$found")" 1
found="$(with '.data.candles_root = .data.cache_root + "/ohlc"')"
check "a root inside the cache is refused" "$(status_of "$found")" 1

# ── the compose file ────────────────────────────────────────────────────────

# a candle root as tools/fyers writes it on beonedge: folders 775, files 664,
# with the downloader's own folders beside 1MIN.
tree() {
    local day
    rm -rf "$WORK/ohlc"
    mkdir -p "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024" "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024" \
        "$WORK/ohlc/_raw/1MIN/history" "$WORK/ohlc/_state"
    for day in 2024-03-27 2024-03-28; do
        printf 'x' > "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024/$day.bin.zst"
        printf 'x' > "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/$day.bin.zst"
    done
    find "$WORK/ohlc" -type d -exec chmod 775 {} +
    find "$WORK/ohlc" -type f -exec chmod 664 {} +
}

tree
mkdir -p "$WORK/archive" "$WORK/span" "$WORK/rates" "$WORK/cache" "$WORK/data" \
    "$WORK/home/market" "$WORK/home/registry" "$WORK/home/lots"
config() {
    env SSP_VERSION=1.2.3 SSP_UID=10001 SSP_ARCHIVE_ROOT="$WORK/archive" SSP_SPAN_ROOT="$WORK/span" \
        SSP_RATES_ROOT="$WORK/rates" SSP_RECORDER_ROOT="$WORK/recorder" SSP_CACHE_ROOT="$WORK/cache" SSP_APP_DATA_ROOT="$WORK/data" \
        SSP_MARKET_ROOT="$WORK/home/market" SSP_REGISTRY_ROOT="$WORK/home/registry" \
        SSP_LOTS_ROOT="$WORK/home/lots" "$@" \
        docker compose -p strategy_space -f "$STACK/compose.strategy_space.yml" config --format json
}
config SSP_CANDLES_ROOT="$WORK/ohlc" > "$WORK/config.json" 2> "$WORK/config.err"
check "compose reads the live file" "$?" 0

candles="$(jq -c '[.services.app.volumes[]? | select(.target == "/data/candles")]' "$WORK/config.json")"
check "the app mounts the candle root once" "$(jq length <<<"$candles")" 1
check "from the contract's SSP_CANDLES_ROOT" "$(jq -r '.[0].source' <<<"$candles")" "$WORK/ohlc"
check "as a bind" "$(jq -r '.[0].type' <<<"$candles")" bind
check "read-only" "$(jq -r '.[0].read_only' <<<"$candles")" true
check "never made by docker" "$(jq -r '.[0].bind.create_host_path // false' <<<"$candles")" false
check "the app reads it as SSP_CANDLES_DIR" "$(jq -r '.services.app.environment.SSP_CANDLES_DIR' "$WORK/config.json")" /data/candles
feed="$(jq -c '[.services.feed.volumes[]? | select(.target == "/data/candles")]' "$WORK/config.json")"
check "the feed mounts the candle root once" "$(jq length <<<"$feed")" 1
check "the feed's mount is the contract's root" "$(jq -r '.[0].source' <<<"$feed")" "$WORK/ohlc"
check "the feed's mount is read-only" "$(jq -r '.[0].read_only' <<<"$feed")" true
check "the feed's mount is never made by docker" "$(jq -r '.[0].bind.create_host_path // false' <<<"$feed")" false
check "the feed reads it as SSP_CANDLES_DIR" "$(jq -r '.services.feed.environment.SSP_CANDLES_DIR' "$WORK/config.json")" /data/candles
# E29 T1 changed these two on purpose: they said "the app alone".
check "no service but the app and the feed mounts it" \
    "$(jq '[.services | to_entries[] | select(.key != "app" and .key != "feed") | .value.volumes[]? | select(.source == $c or .target == "/data/candles")] | length' \
        --arg c "$WORK/ohlc" "$WORK/config.json")" 0
check "no service but the app and the feed names SSP_CANDLES_DIR" \
    "$(jq '[.services | to_entries[] | select(.key != "app" and .key != "feed") | .value.environment // {} | has("SSP_CANDLES_DIR") | select(.)] | length' \
        "$WORK/config.json")" 0
config SSP_CANDLES_ROOT= > /dev/null 2> "$WORK/unset.err"
check "the compose file refuses to start without the root" "$?" 1
holds "and names it" "$(cat "$WORK/unset.err")" "SSP_CANDLES_ROOT must be set by the deploy script"

# ── DEP-17: the caps and every other setting are unchanged ─────────────────

caps="$(jq -r '[.services | to_entries[] | "\(.key) \(.value.cpus) \(.value.mem_limit)"] | sort | join(", ")' "$WORK/config.json")"
check "DEP-6's caps are unchanged" "$caps" "app 3 3221225472, feed 0.5 268435456, postgres 1 1073741824, worker 3 5368709120"
check "the app's other settings are unchanged" \
    "$(jq -r '.services.app.environment | del(.SSP_CANDLES_DIR) | keys | join(" ")' "$WORK/config.json")" \
    "MALLOC_ARENA_MAX SSP_ACCESS_AUD SSP_ACCESS_TEAM_DOMAIN SSP_ADMIN_PASSWORD SSP_ADMIN_USERNAME SSP_APP_DATA_DIR SSP_ARCHIVE_DIR SSP_AUDIT_DAYS SSP_CACHE_BUDGET_GIB SSP_CACHE_DIR SSP_DATABASE_URL SSP_FEED_DATABASE_URL SSP_HOME SSP_HTTP_ADDR SSP_INSTRUMENTS_DIR SSP_LIVE_KITE_API_KEY SSP_LIVE_KITE_USER_ID SSP_LIVE_TOKEN_CF_CLIENT_ID SSP_LIVE_TOKEN_CF_CLIENT_SECRET SSP_LIVE_TOKEN_TOTP_SEED SSP_LIVE_TOKEN_URL SSP_LOG SSP_LOT_MASTER_URL SSP_MAX_ANALYSIS_JOBS SSP_MAX_BUILDER_JOBS SSP_MAX_JOBS_PER_USER SSP_MAX_REPLAYS_PER_USER SSP_MAX_TRIALS_PER_SWEEP SSP_MCP_ACCESS_AUD SSP_RATES_DIR SSP_REQUIRE_ACCESS SSP_RUNNING_DIR SSP_SESSION_DAYS SSP_SPAN_DIR SSP_WHATIF_DIR TZ"
config SSP_CANDLES_ROOT="$WORK/ohlc" SSP_MAX_EVENTS_PER_RUN=1000000 > "$WORK/leftover.json" 2> /dev/null
check "a leftover setting in .env changes nothing" "$(cmp -s "$WORK/config.json" "$WORK/leftover.json" && echo same)" same
check "the worker's settings are unchanged" \
    "$(jq -r '.services.worker.environment | keys | join(" ")' "$WORK/config.json")" \
    "SSP_APP_DATA_DIR SSP_DATABASE_URL SSP_MAX_ANALYSIS_JOBS SSP_WORKER_CPU_SECONDS SSP_WORKER_MEMORY_MIB SSP_WORKER_WALL_SECONDS TZ"

# ── the deploy's checks ─────────────────────────────────────────────────────

# a stack whose compose file is this release's: P as _ssp_lib.sh loads it.
fresh() {
    rm -rf "$WORK/stack"
    mkdir -p "$WORK/stack"
    cp "$STACK/compose.strategy_space.yml" "$WORK/stack/compose.yml"
    grep -v CANDLES "$WORK/stack/compose.yml" > "$WORK/stack/before.yml"
}

# run <candle root> <compose json> <function...> — a deploy-side function, with
# compose's reading of the file stood in by a JSON file.
run() {
    bash -c '
        set -euo pipefail
        source "$1/_ssp_lib.sh"
        source "$1/_ssp_candles.sh"
        P=([data_candles]="$2" [compose_file]="$4/compose.yml" [data_uid]=10001)
        CONFIG="$3"
        compose() { cat "$CONFIG"; }
        shift 4
        "$@"
    ' _ "$SHARED" "$1" "$2" "$WORK/stack" "${@:3}" 2>&1
    printf 'status %s\n' "$?"
}

fresh
tree
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy accepts the root as written on beonedge" "$(status_of "$found")" 0
holds "and says the app reads it" "$found" "candle files: $WORK/ohlc"

found="$(run "$WORK/no-such-root" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a missing root" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/no-such-root"

found="$(run "" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a release that mounts candles with no candles_root" "$(status_of "$found")" 1
holds "and says where it goes" "$found" "candles_root"

rm -rf "$WORK/ohlc/1MIN"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a root with no 1MIN folder" "$(status_of "$found")" 1
holds "and says so" "$found" "no 1MIN folder"

tree
chmod 770 "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a folder the app cannot read" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024 is mode 770"

tree
chmod 660 "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024/2024-03-28.bin.zst"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a day file the app cannot read" "$(status_of "$found")" 1
holds "naming it" "$found" "2024-03-28.bin.zst is mode 660"

tree
chmod 770 "$WORK/ohlc"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a root the app cannot enter" "$(status_of "$found")" 1

tree
chmod 700 "$WORK/ohlc/_raw" "$WORK/ohlc/_state"
printf 'x' > "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/2024-03-29.bin.zst.partial"
chmod 600 "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/2024-03-29.bin.zst.partial"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "the downloader's own folders and a .partial are no refusal" "$(status_of "$found")" 0

# daytree — tree, with the year files tools/fyers writes under 1DAY (E29 T5).
daytree() {
    tree
    mkdir -p "$WORK/ohlc/1DAY/INDEX/NSE/NIFTY" "$WORK/ohlc/1DAY/EQUITY/NSE"
    printf 'x' > "$WORK/ohlc/1DAY/INDEX/NSE/NIFTY/2024.bin.zst"
    printf 'x' > "$WORK/ohlc/1DAY/EQUITY/NSE/2024.bin.zst"
    find "$WORK/ohlc/1DAY" -type d -exec chmod 775 {} +
    find "$WORK/ohlc/1DAY" -type f -exec chmod 664 {} +
}

daytree
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a root with readable year files under 1DAY passes" "$(status_of "$found")" 0

daytree
chmod 770 "$WORK/ohlc/1DAY/INDEX/NSE/NIFTY"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a 1DAY folder the app cannot read" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc/1DAY/INDEX/NSE/NIFTY is mode 770"

daytree
chmod 660 "$WORK/ohlc/1DAY/EQUITY/NSE/2024.bin.zst"
found="$(run "$WORK/ohlc" "$WORK/config.json" ssp_assert_candles)"
check "a deploy refuses a year file the app cannot read" "$(status_of "$found")" 1
holds "naming it" "$found" "1DAY/EQUITY/NSE/2024.bin.zst is mode 660"

# altered <jq filter> — the deploy's gate over the configuration, changed.
tree
altered() {
    jq "$1" --arg w "$WORK" "$WORK/config.json" > "$WORK/altered.json"
    run "$WORK/ohlc" "$WORK/altered.json" ssp_assert_candles
}
mount='(.services.app.volumes[] | select(.target == "/data/candles"))'

found="$(altered "$mount.read_only = false")"
check "the gate refuses a writable candle mount" "$(status_of "$found")" 1
holds "naming the mount" "$found" "$WORK/ohlc"

found="$(altered '.services.worker.volumes += [{"type": "bind", "source": ($w + "/ohlc"), "target": "/data/candles", "read_only": true, "bind": {}}]')"
check "the gate refuses the candle root in the worker" "$(status_of "$found")" 1
holds "naming the worker" "$found" "worker"

found="$(altered '.services.feed.volumes += [{"type": "bind", "source": ($w + "/ohlc"), "target": "/data/ohlc", "read_only": true, "bind": {}}]')"
check "the gate refuses the candle root at another place in the feed" "$(status_of "$found")" 1

feedmount='(.services.feed.volumes[] | select(.target == "/data/candles"))'
found="$(altered "$feedmount.read_only = false")"
check "the gate refuses a writable feed mount" "$(status_of "$found")" 1
holds "naming the feed" "$found" "feed:"

found="$(altered '.services.feed.environment.SSP_CANDLES_DIR = "/data/archive"')"
check "the gate refuses a feed whose setting names another folder" "$(status_of "$found")" 1
holds "and says the feed's" "$found" "feed: SSP_CANDLES_DIR"

found="$(altered 'del(.services.feed.volumes[] | select(.target == "/data/candles"))')"
check "the gate refuses a feed with no candle mount" "$(status_of "$found")" 1

found="$(altered 'del(.services.feed.volumes[] | select(.target == "/data/candles")) | del(.services.feed.environment.SSP_CANDLES_DIR)')"
check "a reload after a rollback to a release whose feed reads no candles passes" "$(status_of "$found")" 0

found="$(altered '.services.postgres.volumes += [{"type": "bind", "source": ($w + "/ohlc"), "target": "/data/candles", "read_only": true, "bind": {}}] | .services.postgres.environment.SSP_CANDLES_DIR = "/data/candles"')"
check "the gate refuses a third service, mounted as the two are" "$(status_of "$found")" 1
holds "naming it" "$found" "postgres:"

found="$(altered '.services.app.environment.SSP_CANDLES_DIR = "/data/archive"')"
check "the gate refuses an SSP_CANDLES_DIR that is not the mount" "$(status_of "$found")" 1
holds "and says which" "$found" "SSP_CANDLES_DIR"

found="$(altered "$mount.source = \$w + \"/archive\"")"
check "the gate refuses another folder mounted where the candles go" "$(status_of "$found")" 1

found="$(altered "$mount.bind.create_host_path = true")"
check "the gate refuses a candle root docker would make" "$(status_of "$found")" 1

found="$(altered "$mount.target = \"/data/elsewhere\"")"
check "the gate refuses the candle root mounted anywhere else" "$(status_of "$found")" 1

found="$(altered 'del(.services.app.volumes[] | select(.target == "/data/candles"))')"
check "the gate refuses an app with no candle mount" "$(status_of "$found")" 1

fresh
cp "$WORK/stack/before.yml" "$WORK/stack/compose.yml"
found="$(run "" "$WORK/config.json" ssp_assert_candles)"
check "a reload of a release that mounts no candles asks for none" "$found" "status 0"

calls() { grep -c "$2" "$SHARED/$1" || true; }
check "the deploy and the reload assert the candles" "$(calls _ssp_deploy.sh ssp_assert_candles)" 2
check "the rollback never checks them" "$(calls _ssp_rollback.sh candles)" 0
first_of() {
    awk -v main="$1" '
        $0 ~ "^" main "\\(\\)" { inside = 1; next }
        inside && /^}/ { print "neither"; exit }
        inside && /ssp_use_version/ { print "version"; exit }
        inside && /ssp_assert_candles/ { print "gate"; exit }
    ' "$SHARED/_ssp_deploy.sh"
}
check "the deploy names its release before the candle gate reads compose" "$(first_of ssp_deploy_main)" version
check "the reload names its release before the candle gate reads compose" "$(first_of ssp_reload_main)" version
check "the deploy script loads the check" \
    "$(grep -c 'source "$HERE/_ssp_candles.sh"' "$STACK/strategy_space_deploy.sh")" 1
check "every bundle ships it" \
    "$(grep -c '^SSP_SHARED_SCRIPTS=(.*_ssp_candles\.sh' "$ROOT/release_manager/lib/stacks.sh")" 1
check "_ssp_candles.sh is under 400 lines" \
    "$(length="$(wc -l < "$SHARED/_ssp_candles.sh" 2>/dev/null || echo 9999)"; ((length < 400)) && echo yes || echo "no: $length")" yes

printf '#!/usr/bin/env bash\nenv | grep "^SSP_" > "%s/stack/docker.env"\n' "$WORK" > "$WORK/stack/docker"
chmod +x "$WORK/stack/docker"
found="$(bash -c '
    set -euo pipefail
    source "$1/_ssp_lib.sh"
    P=([data_archive]=/a [data_span]=/s [data_rates]=/r [data_candles]="$2/ohlc" [data_cache]=/c
       [data_app]=/d [data_market]=/m [data_registry]=/g [data_lots]=/l [data_uid]=10001
       [stack_dir]="$2/stack" [docker]="$2/stack/docker" [compose_project]=strategy_space
       [compose_file]="$2/stack/compose.yml")
    ssp_use_version 1.2.3
    compose config
' _ "$SHARED" "$WORK" 2>&1; printf 'status %s\n' "$?")"
check "compose runs" "$(status_of "$found")" 0
holds "compose is given the candle root" "$(cat "$WORK/stack/docker.env" 2>/dev/null)" "SSP_CANDLES_ROOT=$WORK/ohlc"
check "the contract's root is loaded as data_candles" \
    "$(grep -c 'data_candles: .data.candles_root,' "$SHARED/_ssp_lib.sh")" 1

# ── the export and the readiness check ──────────────────────────────────────

check "the export no longer passes SSP_CANDLES_DIR by" \
    "$(grep -c 'SSP_CANDLES_DIR|' "$ROOT/release_manager/lib/ops_export.sh")" 0
check "the readiness check no longer says candles are not configured" \
    "$(grep -c 'not configured until tickvault' "$ROOT/release_manager/lib/ops_operate.sh")" 0

# diagnose reads the modes as the deploy user and changes nothing.
diagnosed() {
    bash -c '
        set -u
        source "$1/release_manager/lib/remote_state.sh"
        paths_get() { jq -r "$2 // \"\"" "$1"; }
        paths_get_opt() { paths_get "$@"; }
        ssp_ssh() { eval "$1"; }
        remote_state_fetch "$2"
        printf "%s\n" "$REMOTE_STATE" | sed -n "s/^CANDLES=//p"
    ' _ "$ROOT" "$WORK/paths.json"
}
tree
jq --arg c "$WORK/ohlc" '.data.candles_root = $c' "$STACK/paths.json" > "$WORK/paths.json"
check "diagnose: a root the app can read" "$(diagnosed)" readable
chmod 770 "$WORK/ohlc/1MIN/INDEX"
check "diagnose: a folder below 1MIN it cannot enter" "$(diagnosed)" unreadable
tree
rm -rf "$WORK/ohlc/1MIN"
check "diagnose: a root with no 1MIN folder" "$(diagnosed)" "no-1min"
jq --arg c "$WORK/no-such-root" '.data.candles_root = $c' "$STACK/paths.json" > "$WORK/paths.json"
check "diagnose: a missing root" "$(diagnosed)" missing
jq '.data.candles_root = null' "$STACK/paths.json" > "$WORK/paths.json"
check "diagnose: no candles_root in the contract" "$(diagnosed)" unconfigured

exit "$FAILED"
