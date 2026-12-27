#!/usr/bin/env bash
# The test stack's candle files (D73): its own OHLC root, read-only at
# /data/candles and never made by docker, with SSP_CANDLES_DIR naming it; up
# refuses a folder or day file the app's uid cannot read as other, naming the
# first; the gate refuses a writable, other-source or made mount; and the
# script, split under 400 lines, keeps every command it had.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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

# ── the modes up checks ─────────────────────────────────────────────────────

# a candle root as tools/fyers writes it on beonedge: umask 0002, folders 775,
# files 664, with the downloader's own folders beside 1MIN.
tree() {
    local day
    rm -rf "$WORK/ohlc"
    mkdir -p "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024" "$WORK/ohlc/1MIN/INDEX/NSE/INDIAVIX/2024" \
        "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024" "$WORK/ohlc/1MIN/EQUITY/NSE/2024" \
        "$WORK/ohlc/_raw/1MIN/history" "$WORK/ohlc/_state"
    for day in 2024-03-27 2024-03-28; do
        printf 'x' > "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024/$day.bin.zst"
        printf 'x' > "$WORK/ohlc/1MIN/INDEX/NSE/INDIAVIX/2024/$day.bin.zst"
        printf 'x' > "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/$day.bin.zst"
        printf 'x' > "$WORK/ohlc/1MIN/EQUITY/NSE/2024/$day.bin.zst"
    done
    printf 'x' > "$WORK/ohlc/_raw/1MIN/history/answer.json.zst"
    find "$WORK/ohlc" -type d -exec chmod 775 {} +
    find "$WORK/ohlc" -type f -exec chmod 664 {} +
}

# modes <root> — up's check, in a shell of its own, as ssp_test.sh runs it.
modes() {
    bash -c '
        set -euo pipefail
        die() { printf "ssp_test: %s\n" "$*" >&2; exit 1; }
        say() { printf "   %s\n" "$*"; }
        source "$1/_ssp_test_up.sh"
        check_candle_modes "$2"
    ' _ "$TEST_STACK" "$1" 2>&1
    printf 'status %s\n' "$?"
}

tree
found="$(modes "$WORK/ohlc")"
check "a root as written on beonedge passes" "$(status_of "$found")" 0
holds "and says the app can read it" "$found" "readable by the app as other"

chmod 770 "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024"
found="$(modes "$WORK/ohlc")"
check "a day folder without o+rx is refused" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024"
holds "with its mode" "$found" "770"

tree
chmod 774 "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY"
found="$(modes "$WORK/ohlc")"
check "a folder others can list but not enter is refused" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY"

tree
chmod 771 "$WORK/ohlc/1MIN/EQUITY/NSE/2024"
found="$(modes "$WORK/ohlc")"
check "a folder others can enter but not list is refused" "$(status_of "$found")" 1

tree
chmod 660 "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/2024-03-28.bin.zst"
found="$(modes "$WORK/ohlc")"
check "a day file without o+r is refused" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/2024-03-28.bin.zst"
holds "with its mode" "$found" "660"

tree
chmod 660 "$WORK/ohlc/1MIN/INDEX/NSE/NIFTY/2024/2024-03-27.bin.zst" \
    "$WORK/ohlc/1MIN/INDEX/NSE/INDIAVIX/2024/2024-03-28.bin.zst"
found="$(modes "$WORK/ohlc")"
check "two offenders: refused" "$(status_of "$found")" 1
check "the first alone is named" "$(grep -c '\.bin\.zst' <<<"$found")" 1

tree
printf 'x' > "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/2024-03-29.bin.zst.partial"
printf 'x' > "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/notes.txt"
chmod 600 "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/2024-03-29.bin.zst.partial" \
    "$WORK/ohlc/1MIN/CHAIN/NSE/NIFTY/2024/notes.txt"
found="$(modes "$WORK/ohlc")"
check "a .partial or another file it never reads is no refusal" "$(status_of "$found")" 0

tree
chmod 700 "$WORK/ohlc/_raw" "$WORK/ohlc/_state"
found="$(modes "$WORK/ohlc")"
check "the downloader's own folders are not walked" "$(status_of "$found")" 0

tree
chmod 770 "$WORK/ohlc/1MIN"
found="$(modes "$WORK/ohlc")"
check "1MIN itself without o+rx is refused" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc/1MIN "

tree
chmod 770 "$WORK/ohlc"
found="$(modes "$WORK/ohlc")"
check "the root without o+rx is refused" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc "

tree
rm -rf "$WORK/ohlc/1MIN"
found="$(modes "$WORK/ohlc")"
check "a root with no 1MIN folder is refused" "$(status_of "$found")" 1
holds "and says so" "$found" "no 1MIN folder"

found="$(modes "$WORK/no-such-root")"
check "a missing root is refused" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/no-such-root"

# ── the compose file and the gate ───────────────────────────────────────────

tree
mkdir -p "$WORK/archive" "$WORK/span" "$WORK/rates" "$WORK/home/market" "$WORK/home/registry" "$WORK/home/lots"
SSP_VERSION=1.2.3 SSP_UID=10001 SSP_ARCHIVE_ROOT="$WORK/archive" SSP_SPAN_ROOT="$WORK/span" SSP_RATES_ROOT="$WORK/rates" SSP_RECORDER_ROOT="$WORK/recorder" \
    SSP_MARKET_ROOT="$WORK/home/market" SSP_REGISTRY_ROOT="$WORK/home/registry" \
    SSP_LOTS_ROOT="$WORK/home/lots" SSP_CANDLES_ROOT="$WORK/ohlc" \
    docker compose -p ssp_test -f "$TEST_STACK/compose.ssp_test.yml" config --format json \
    > "$WORK/config.json" 2> "$WORK/config.err"
check "compose reads the file" "$?" 0

candles="$(jq -c '[.services.app.volumes[]? | select(.target == "/data/candles")]' "$WORK/config.json")"
check "the app mounts the candle root once" "$(jq length <<<"$candles")" 1
check "from the test's own SSP_CANDLES_ROOT" "$(jq -r '.[0].source' <<<"$candles")" "$WORK/ohlc"
check "as a bind" "$(jq -r '.[0].type' <<<"$candles")" bind
check "read-only" "$(jq -r '.[0].read_only' <<<"$candles")" true
check "never made by docker" "$(jq -r '.[0].bind.create_host_path // false' <<<"$candles")" false
check "the app reads it as SSP_CANDLES_DIR" "$(jq -r '.services.app.environment.SSP_CANDLES_DIR' "$WORK/config.json")" /data/candles
check "no other service mounts it" \
    "$(jq '[.services | to_entries[] | select(.key != "app") | .value.volumes[]? | select(.source == $c)] | length' \
        --arg c "$WORK/ohlc" "$WORK/config.json")" 0
holds "the compose file refuses to start without the root" \
    "$(grep -c 'SSP_CANDLES_ROOT:?' "$TEST_STACK/compose.ssp_test.yml")" 1

BEONEDGE_CORES=8
BEONEDGE_MEMORY=$((14917 * 1048576))

# gated <config.json> — the script's own gate over a configuration.
gated() {
    bash -c '
        set -euo pipefail
        die() { printf "ssp_test: %s\n" "$*" >&2; exit 1; }
        say() { printf "   %s\n" "$*"; }
        source "$1/_ssp_test_up.sh"
        ROOT="$1" COMPOSE_NAME=compose.ssp_test.yml
        SSP_ARCHIVE_ROOT="$3/archive" SSP_SPAN_ROOT="$3/span" SSP_CANDLES_ROOT="$3/ohlc" SSP_RATES_ROOT="$3/rates" SSP_RECORDER_ROOT="$3/recorder"
        SSP_MARKET_ROOT="$3/home/market" SSP_REGISTRY_ROOT="$3/home/registry" SSP_LOTS_ROOT="$3/home/lots"
        SSP_GATE_NPROC="$4" SSP_GATE_MEM_BYTES="$5" CONFIG="$2"
        compose() { cat "$CONFIG"; }
        gate
    ' _ "$TEST_STACK" "$1" "$WORK" "$BEONEDGE_CORES" "$BEONEDGE_MEMORY" 2>&1
    printf 'status %s\n' "$?"
}

# altered <jq filter> — the configuration with the candle mount changed.
altered() {
    jq "$1" --arg w "$WORK" "$WORK/config.json" > "$WORK/altered.json"
    gated "$WORK/altered.json"
}
mount='(.services.app.volumes[] | select(.target == "/data/candles"))'

found="$(gated "$WORK/config.json")"
check "the gate passes the file as it is" "$found" "status 0"

found="$(altered "$mount.read_only = false")"
check "the gate refuses a writable candle mount" "$(status_of "$found")" 1
holds "naming the mount" "$found" "$WORK/ohlc"

cp -a "$WORK/ohlc" "$WORK/ohlc-copy"
found="$(altered "$mount.source = \$w + \"/ohlc-copy\" | $mount.read_only = false")"
check "the gate refuses a writable copy in its place" "$(status_of "$found")" 1
found="$(altered "$mount.source = \$w + \"/ohlc-copy\"")"
check "and a read-only copy: another source" "$(status_of "$found")" 1
holds "naming it" "$found" "$WORK/ohlc-copy"

found="$(altered "$mount.source = \$w + \"/archive\"")"
check "the gate refuses the archive mounted where the candles go" "$(status_of "$found")" 1

found="$(altered "$mount.bind.create_host_path = true")"
check "the gate refuses a candle root docker would make" "$(status_of "$found")" 1

found="$(altered "$mount.target = \"/data/elsewhere\"")"
check "the gate refuses the candle root mounted anywhere else" "$(status_of "$found")" 1

found="$(altered '.services.worker.volumes += [{"type": "bind", "source": ($w + "/ohlc"), "target": "/data/candles", "read_only": true, "bind": {}}]')"
check "the gate refuses the candle root in the worker" "$(status_of "$found")" 1

found="$(altered '.services.app.environment.SSP_CANDLES_DIR = "/data/archive"')"
check "the gate refuses an SSP_CANDLES_DIR that is not the mount" "$(status_of "$found")" 1
holds "and says which" "$found" "SSP_CANDLES_DIR"

found="$(altered '(.services.app.volumes[] | select(.target == "/data/archive")).target = "/data/candles2"')"
check "the gate keeps the archive at /data/archive" "$(status_of "$found")" 1

# ── the script ──────────────────────────────────────────────────────────────

SCRIPTS=("$TEST_STACK/ssp_test.sh" "$TEST_STACK/_ssp_test_up.sh" "$TEST_STACK/_ssp_test_ops.sh")
for file in "${SCRIPTS[@]}"; do
    lines="$(wc -l < "$file" 2>/dev/null || printf 'missing')"
    check "$(basename "$file") is under 400 lines" "$([[ "$lines" =~ ^[0-9]+$ ]] && ((lines < 400)) && printf yes || printf "no: $lines")" yes
    check "$(basename "$file") parses" "$(bash -n "$file" 2>&1 && printf ok)" ok
done
count() { cat "${SCRIPTS[@]}" 2>/dev/null | grep -cF -- "$1" || true; }
check "the root is the test's own" "$(count "CANDLES_ROOT=/srv/data/DATA_DOWNLOADER/OHLC")" 1
check "never the live paths.json's candles_root" "$(count candles_root)" 0
check "it is given to compose" "$(count "export SSP_ARCHIVE_ROOT SSP_SPAN_ROOT SSP_CANDLES_ROOT")" 1
check "and to the gate" "$(count '--arg candles "$SSP_CANDLES_ROOT"')" 1
check "every command ships both halves of the server side" "$(count "_ssp_test_up.sh _ssp_test_ops.sh")" 1
check "the server loads both" "$(grep -c 'source "$HERE/_ssp_test_\(up\|ops\).sh"' "$TEST_STACK/ssp_test.sh")" 2
commands="$(awk '/^server_main\(\)/{s=1} s && /^        [a-z-]+\)/{sub(/^ +/, ""); sub(/\).*/, ""); printf "%s ", $0} s && /^}/{exit}' "$TEST_STACK/ssp_test.sh")"
check "the server answers every command it did" "$commands" "up seed-move down status logs admin-password old-copies drive image-state load-image "
order="$(awk '/^server_up\(\)/{s=1} s && /check_candle_modes "\$SSP_CANDLES_ROOT"/{c=NR} s && /ssp_prepare_data_home /{p=NR} s && /^}/{exit} END{print (c && p && c < p) ? "before" : "after"}' "$TEST_STACK/_ssp_test_up.sh" 2>/dev/null)"
check "up checks the modes before it moves or starts anything" "$order" before
check "never with sudo" "$(grep -hv '^ *#' "${SCRIPTS[@]}" 2>/dev/null | grep -c "sudo " || true)" 0

exit "$FAILED"
