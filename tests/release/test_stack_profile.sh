#!/usr/bin/env bash
# The test stack's resources by the clock (DEP-16, DEP-17, DEP-20):
# profile/profile.sql writes 2/2/2 job limits with job_room off in market hours
# on a trading day, and job_room on at every other moment, weekends, the
# admin's holidays and the evening included, the way the app's calendar names a
# trading day, with two analyses and the measured builder budget of 1024 MiB;
# it writes a row only when it changes. The compose file runs it as
# ssp-test-profile from a mounted folder, so a profile that ssp_test.sh ships
# again reaches the running container, and the gate holds the caps within 80%
# of the box and refuses a fifth service or another image.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TEST_STACK="$ROOT/release_manager/stacks/strategy_space_test"
PG_IMAGE="$(sed -n 's/^def postgres_image: "\(.*\)";$/\1/p' "$TEST_STACK/gate.jq")"
PG=ssp-test-profile-check-$$
MOUNTED=ssp-test-profile-mount-$$
WORK="$(mktemp -d)"
trap 'docker rm -f "$PG" "$MOUNTED" >/dev/null 2>&1; rm -rf "$WORK"' EXIT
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

# ── profile.sql against the pinned Postgres ─────────────────────────────────

docker run -d -q --rm --name "$PG" -e POSTGRES_PASSWORD=check "$PG_IMAGE" >/dev/null
for _ in $(seq 60); do docker exec "$PG" pg_isready -q -h 127.0.0.1 -U postgres 2>/dev/null && break; sleep 1; done
sql() { docker exec -i "$PG" psql -X -q -t -A -v ON_ERROR_STOP=1 -U postgres "$@"; }
sql >/dev/null <<'EOF'
create table settings (key text primary key, value jsonb not null, updated_by uuid null,
    updated_at timestamptz not null default now());
create table exchange_holidays (date date not null, exchange text not null);
create table special_sessions (date date not null, exchange text not null, segment text not null,
    open time not null, close time not null);
insert into settings (key, value) values ('max_builder_jobs', '9'), ('market_hours_hold', 'false');
EOF
docker cp "$TEST_STACK/profile/profile.sql" "$PG:/profile.sql" >/dev/null

# at <IST time> — run profile.sql at that moment; prints the rows it changed.
at() { sql -v now="'$1+05:30'" -f /profile.sql; }
setting() { sql -c "select value::text from settings where key = '$1'"; }
limits() { sql -c "select string_agg(value::text, '/' order by key desc) from settings where key like 'max\_%jobs%'"; }
mode() { printf '%s %s' "$(setting job_room)" "$(limits)"; }

at "2026-12-09 10:00" >/dev/null
check "a trading Wednesday at 10:00: job_room off, 2 builder, 2 per user, 2 analysis" "$(mode)" "false 2/2/2"
check "and no other setting is touched" "$(setting market_hours_hold)" "false"
check "the builder budget is the measured 1024 MiB" "$(setting builder_job_memory_mib)" "1024"
check "an unchanged minute writes nothing" "$(at "2026-12-09 10:01")" ""
at "2026-12-09 08:59" >/dev/null
check "08:59 is after hours: builder jobs start by room, analyses still 2" "$(mode)" "true 2/2/2"
at "2026-12-09 09:00" >/dev/null
check "09:00 is market hours" "$(mode)" "false 2/2/2"
check "and only job_room changes at the close" "$(at "2026-12-09 16:00")" "profile: job_room = true"
check "16:00 is after hours" "$(mode)" "true 2/2/2"
at "2026-12-12 10:00" >/dev/null
check "a Saturday at 10:00 is after hours" "$(mode)" "true 2/2/2"
sql -c "insert into exchange_holidays values ('2026-12-25', 'NSE'), ('2026-12-25', 'BSE')" >/dev/null
at "2026-12-25 10:00" >/dev/null
check "a holiday of both exchanges at 10:00 is after hours" "$(mode)" "true 2/2/2"
sql -c "insert into exchange_holidays values ('2026-12-28', 'NSE')" >/dev/null
at "2026-12-28 10:00" >/dev/null
check "an NSE holiday with BSE open is a trading day, as the app's calendar says" "$(mode)" "false 2/2/2"
sql -c "insert into special_sessions values ('2026-11-08', 'NSE', 'fo', '18:00', '19:15')" >/dev/null
at "2026-11-08 10:00" >/dev/null
check "a Sunday with an evening special session is after hours at 10:00" "$(mode)" "true 2/2/2"
at "2026-11-08 17:50" >/dev/null
check "and in market hours from 15 minutes before it" "$(mode)" "false 2/2/2"
at "2026-11-08 19:45" >/dev/null
check "until 30 minutes after it closes" "$(mode)" "true 2/2/2"

# ── the compose file ────────────────────────────────────────────────────────

mkdir -p "$WORK/archive" "$WORK/span" "$WORK/rates" "$WORK/ohlc" "$WORK/home/market" "$WORK/home/registry" "$WORK/home/lots"
SSP_VERSION=1.2.3 SSP_UID=10001 SSP_ARCHIVE_ROOT="$WORK/archive" SSP_SPAN_ROOT="$WORK/span" SSP_RATES_ROOT="$WORK/rates" SSP_RECORDER_ROOT="$WORK/recorder" \
    SSP_MARKET_ROOT="$WORK/home/market" SSP_REGISTRY_ROOT="$WORK/home/registry" \
    SSP_LOTS_ROOT="$WORK/home/lots" SSP_CANDLES_ROOT="$WORK/ohlc" \
    docker compose -p ssp_test -f "$TEST_STACK/compose.ssp_test.yml" config --format json \
    > "$WORK/config.json" 2> "$WORK/config.err"
check "compose reads the file" "$?" 0
profile() { jq -r ".services.profile$1" "$WORK/config.json"; }
check "ssp-test-profile runs" "$(profile .container_name)" "ssp-test-profile"
check "in the pinned Postgres image" "$(profile .image)" "$PG_IMAGE"
check "reading its profile folder read-only" "$(profile '.volumes[0] | "\(.source) \(.target) \(.read_only)"')" \
    "$TEST_STACK/profile /etc/ssp-test/profile true"
holds "every minute" "$(profile '.command[2]')" "sleep 60"
holds "with now() as the moment" "$(profile '.command[2]')" "-v now='now()' -f /etc/ssp-test/profile/profile.sql"
check "the worker runs up to two analyses" "$(jq -r '.services.worker.environment.SSP_MAX_ANALYSIS_JOBS' "$WORK/config.json")" "2"
check "the app keeps eight malloc arenas, one for each sweep thread" \
    "$(jq -r '.services.app.environment.MALLOC_ARENA_MAX' "$WORK/config.json")" "8"
check "the app is given no builder or per-user count to hold to the live figure" \
    "$(jq -r '.services.app.environment | [has("SSP_MAX_BUILDER_JOBS"), has("SSP_MAX_JOBS_PER_USER")] | join(" ")' "$WORK/config.json")" \
    "false false"

# ── a shipped profile reaches the running container ─────────────────────────

# shipped <stack folder> — ssp_test.sh's own sync_files, its ssh run here, into $WORK/root.
shipped() {
    bash -c '
        set -euo pipefail
        HERE="$1" ROOT="$2" HOST=nowhere COMPOSE_NAME=compose.ssp_test.yml
        ssh() { bash -c "${!#}"; }
        eval "$(sed -n "/^sync_files() {/,/^}/p" "$1/ssp_test.sh")"
        sync_files
    ' _ "$1" "$WORK/root"
}
SHIP="$WORK/ship/strategy_space_test"
mkdir -p "$WORK/ship/strategy_space" "$WORK/ship/_shared"
cp -R "$TEST_STACK" "$SHIP"
cp "$TEST_STACK/../strategy_space/paths.json" "$WORK/ship/strategy_space/"
cp "$TEST_STACK/../_shared/_ssp_data_home.sh" "$WORK/ship/_shared/"
shipped "$SHIP"
source_dir="$(profile '.volumes[0].source')"
target_dir="$(profile '.volumes[0].target')"
docker run -d -q --rm --name "$MOUNTED" \
    --mount "type=bind,source=$WORK/root/${source_dir#"$TEST_STACK"/},target=$target_dir,readonly" \
    --mount "type=bind,source=$WORK/root/profile/profile.sql,target=/by-name/profile.sql,readonly" \
    "$PG_IMAGE" sleep 300 >/dev/null
printf '%s\n' '-- shipped again' >> "$SHIP/profile/profile.sql"
touch "$WORK/root/profile.sql"
shipped "$SHIP"
check "a profile shipped again reaches the running container through its folder" \
    "$(docker exec "$MOUNTED" tail -n 1 "$target_dir/profile.sql")" "-- shipped again"
check "where a file mounted by name keeps the copy it was started with" \
    "$(docker exec "$MOUNTED" tail -n 1 /by-name/profile.sql)" "returning 'profile: ' || key || ' = ' || value::text;"
check "the folder and the file are readable by the container's uid" \
    "$(stat -c '%a' "$WORK/root/profile" "$WORK/root/profile/profile.sql" | tr '\n' ' ')" "755 644 "
check "and the old top-level profile.sql is removed" "$([[ -e "$WORK/root/profile.sql" ]] && echo kept || echo removed)" "removed"
check "the app and the worker give way at CPU weight 256" \
    "$(jq -r '[.services.app.cpu_shares, .services.worker.cpu_shares] | join(" ")' "$WORK/config.json")" "256 256"

# ── the gate ────────────────────────────────────────────────────────────────

# gated <config.json> <cores> <memory bytes> — the script's own gate on a box.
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
    ' _ "$TEST_STACK" "$1" "$WORK" "$2" "$3" 2>&1
    printf 'status %s\n' "$?"
}
BEONEDGE_CORES=8
BEONEDGE_MEMORY=$((14917 * 1048576))
altered() {
    jq "$1" "$WORK/config.json" > "$WORK/altered.json"
    gated "$WORK/altered.json" "$BEONEDGE_CORES" "$BEONEDGE_MEMORY"
}

check "the gate passes the file on beonedge's 8 cores and 14,917 MiB" \
    "$(gated "$WORK/config.json" "$BEONEDGE_CORES" "$BEONEDGE_MEMORY")" "status 0"
found="$(altered '.services.app.cpus = 7')"
check "the gate refuses a container above 80% of the cores" "$(status_of "$found")" 1
holds "naming it" "$found" "app: its CPU cap is above 80% of the box's 8 cores"
found="$(altered '.services.worker.mem_limit = "6442450944" | .services.worker.memswap_limit = "6442450944"')"
check "the gate refuses memory caps above 80% of the box" "$(status_of "$found")" 1
holds "and says so" "$found" "more than 80% of the box's memory"
found="$(altered '.services.worker.cpu_shares = 1024')"
check "the gate refuses the worker at the live stack's CPU weight" "$(status_of "$found")" 1
found="$(altered '.services.profile.image = "postgres:latest"')"
check "the gate refuses the profile in another image" "$(status_of "$found")" 1
found="$(altered '.services.profile.volumes[0].read_only = false')"
check "the gate refuses a writable profile folder" "$(status_of "$found")" 1
found="$(altered '.services.extra = .services.profile')"
check "the gate refuses a fifth service" "$(status_of "$found")" 1
found="$(altered '.services.worker.command = ["sh"]')"
check "the worker still may not replace its command" "$(status_of "$found")" 1

exit "$FAILED"
